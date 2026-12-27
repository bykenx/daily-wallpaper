use crate::db::Database;
use crate::platform;
use crate::service::image_cache;
use crate::settings::{FieldChanged, Settings, SettingsPatch, SettingsStore};
use crate::source;
use anyhow::{anyhow, Result};
use chrono::{Local, Timelike};
use reqwest::Client;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

const AUTO_UPDATE_RETRY_COUNT: usize = 5;
const AUTO_UPDATE_RETRY_INTERVAL: Duration = Duration::from_secs(30);
const SCHEDULER_CHECK_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct AutoUpdater {
    client: Client,
    db: Database,
    settings: SettingsStore,
    lock: Arc<Mutex<()>>,
}

impl AutoUpdater {
    pub fn new(client: Client, db: Database, settings: SettingsStore) -> Self {
        Self {
            client,
            db,
            settings,
            lock: Arc::new(Mutex::new(())),
        }
    }

    /// Starts the background scheduler and settings listener on the current Tokio runtime
    /// (used by the lightweight background tray daemon).
    pub fn start(self) {
        // 1. Periodic scheduler & missed-update checker (every 30s)
        let periodic = self.clone();
        tokio::spawn(async move {
            periodic.run_if_needed().await;
            let mut ticker = tokio::time::interval(SCHEDULER_CHECK_INTERVAL);
            loop {
                ticker.tick().await;
                periodic.run_if_needed().await;
            }
        });

        self.start_settings_listener(true);
    }

    /// Starts only the local settings reaction listener without the periodic scheduler
    /// (used by the ephemeral `--ui` GUI child process).
    pub fn start_ui_listener(self) {
        self.start_settings_listener(false);
    }

    fn start_settings_listener(self, run_scheduler_on_change: bool) {
        // React to settings changes (current_image, auto_update, time_to_update, auto_run_at_system_boot)
        let listener = self.clone();
        let mut rx = self.settings.subscribe();
        tokio::spawn(async move {
            while let Ok(event) = rx.recv().await {
                if !event.from_disk_reload {
                    if event.changed.contains(FieldChanged::AUTO_RUN_AT_SYSTEM_BOOT) {
                        let enabled = event.settings.auto_run_at_system_boot;
                        tracing::info!("设置开机自启: {enabled}");
                        let _ = tokio::task::spawn_blocking(move || {
                            platform::set_start_at_login(enabled);
                        })
                        .await;
                    }

                    if event.changed.contains(FieldChanged::CURRENT_IMAGE)
                        && !event.image_already_applied
                    {
                        let url = event.settings.current_image.clone();
                        if !url.is_empty() {
                            let updater = listener.clone();
                            tokio::spawn(async move {
                                if let Err(err) = updater.apply_image_with_retry(&url).await {
                                    tracing::error!("应用壁纸失败: {err}");
                                }
                            });
                        }
                    }
                }

                if run_scheduler_on_change
                    && event
                        .changed
                        .intersects(FieldChanged::AUTO_UPDATE | FieldChanged::TIME_TO_UPDATE)
                {
                    let updater = listener.clone();
                    tokio::spawn(async move {
                        updater.run_if_needed().await;
                    });
                }
            }
        });
    }

    pub async fn run_if_needed(&self) {
        let _guard = self.lock.lock().await;
        let current = self.settings.get();
        if !is_auto_update_due_today(&current) {
            return;
        }

        tracing::info!("触发今日壁纸自动更新...");
        let mut image_url = None;
        for attempt in 1..=AUTO_UPDATE_RETRY_COUNT {
            match fetch_today_image_url(&self.client, &current).await {
                Ok(url) => {
                    image_url = Some(url);
                    break;
                }
                Err(err) => {
                    tracing::warn!(
                        "自动获取壁纸失败 ({attempt}/{AUTO_UPDATE_RETRY_COUNT}): {err}"
                    );
                    if attempt < AUTO_UPDATE_RETRY_COUNT {
                        tokio::time::sleep(AUTO_UPDATE_RETRY_INTERVAL).await;
                    }
                }
            }
        }

        let Some(url) = image_url else {
            return;
        };

        if let Err(err) = self.apply_image_with_retry(&url).await {
            tracing::error!("自动更新设置壁纸失败: {err}");
            return;
        }

        let today = Local::now().format("%Y-%m-%d").to_string();
        let _ = self.settings.update_with_applied_image(SettingsPatch {
            current_image: Some(url),
            last_auto_update_date: Some(today),
            ..Default::default()
        });
    }

    pub async fn apply_image_once(&self, url: &str) -> Result<()> {
        let saved_path = image_cache::get_or_download(&self.client, &self.db, url).await?;
        let path_clone = saved_path.clone();
        tokio::task::spawn_blocking(move || platform::set_wallpaper(&path_clone)).await??;
        // Pre-warm blurred ambient background in background
        let bg_path = saved_path.clone();
        tokio::task::spawn_blocking(move || {
            let _ = image_cache::get_or_create_blurred_bg(&bg_path);
        });
        tracing::info!("切换壁纸成功: {}", saved_path.display());
        Ok(())
    }

    pub async fn apply_image_with_retry(&self, url: &str) -> Result<()> {
        let mut last_err = None;
        for attempt in 1..=AUTO_UPDATE_RETRY_COUNT {
            match self.apply_image_once(url).await {
                Ok(()) => return Ok(()),
                Err(err) => {
                    tracing::warn!(
                        "下载并设置壁纸失败 ({attempt}/{AUTO_UPDATE_RETRY_COUNT}): {err}"
                    );
                    last_err = Some(err);
                    if attempt < AUTO_UPDATE_RETRY_COUNT {
                        tokio::time::sleep(AUTO_UPDATE_RETRY_INTERVAL).await;
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow!("设置壁纸失败")))
    }
}

pub fn normalize_update_time(update_time: &str) -> Option<(u32, u32)> {
    let mut parts = update_time.trim().split(':');
    let hour: u32 = parts.next()?.parse().ok()?;
    let minute: u32 = parts.next()?.parse().ok()?;
    if hour < 24 && minute < 60 {
        Some((hour, minute))
    } else {
        None
    }
}

fn is_auto_update_due_today(settings: &Settings) -> bool {
    if !settings.auto_update || settings.time_to_update.trim().is_empty() {
        return false;
    }
    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    if settings.last_auto_update_date == today {
        return false;
    }
    let Some((hour, minute)) = normalize_update_time(&settings.time_to_update) else {
        return false;
    };
    now.hour() * 60 + now.minute() >= hour * 60 + minute
}

async fn fetch_today_image_url(client: &Client, settings: &Settings) -> Result<String> {
    let item = source::get_today(client, settings.effective_source()).await?;
    let url = item.preferred_url(settings.quality_first).to_string();
    if url.is_empty() {
        return Err(anyhow!("壁纸源未返回图片地址"));
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_update_time() {
        assert_eq!(normalize_update_time("08:30:00"), Some((8, 30)));
        assert_eq!(normalize_update_time("9:05"), Some((9, 5)));
        assert_eq!(normalize_update_time("25:00"), None);
        assert_eq!(normalize_update_time(""), None);
    }
}
