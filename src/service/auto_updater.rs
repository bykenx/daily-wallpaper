use crate::db::Database;
use crate::platform;
use crate::service::image_cache;
use crate::settings::{Settings, SettingsStore};
use crate::source;
use anyhow::{anyhow, Result};
use jiff::ZonedDateTime;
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

    /// Starts the background scheduler on the current Tokio runtime
    /// (used by the lightweight background tray daemon).
    pub fn start(self) {
        tokio::spawn(async move {
            let mut rx = self.settings.subscribe();
            let mut prev = rx.borrow_and_update().clone();
            let mut ticker = tokio::time::interval(SCHEDULER_CHECK_INTERVAL);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            self.run_if_needed().await;

            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        self.run_if_needed().await;
                    }
                    res = rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                        let next = rx.borrow_and_update().clone();
                        let schedule_changed = prev.auto_update != next.auto_update
                            || prev.time_to_update != next.time_to_update;
                        prev = next;
                        if schedule_changed {
                            self.run_if_needed().await;
                        }
                    }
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

        let today = ZonedDateTime::now().strftime("%Y-%m-%d").to_string();
        let _ = self.settings.update(|s| {
            s.current_image = url;
            s.last_auto_update_date = today;
        });
    }

    pub async fn apply_image_once(&self, url: &str) -> Result<()> {
        let saved_path = image_cache::get_or_download(&self.client, &self.db, url).await?;
        let path_clone = saved_path.clone();
        tokio::task::spawn_blocking(move || platform::set_wallpaper(&path_clone)).await??;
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
    let now = ZonedDateTime::now();
    let today = now.strftime("%Y-%m-%d").to_string();
    if settings.last_auto_update_date == today {
        return false;
    }
    let Some((hour, minute)) = normalize_update_time(&settings.time_to_update) else {
        return false;
    };
    (now.hour() as u32) * 60 + (now.minute() as u32) >= hour * 60 + minute
}

async fn fetch_today_image_url(client: &Client, settings: &Settings) -> Result<String> {
    let item = source::get_today(client, settings.current_source).await?;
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
