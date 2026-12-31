pub mod auto_updater;
pub mod image_cache;

use crate::config;
use crate::db::Database;
use crate::platform;
use crate::service::auto_updater::AutoUpdater;
use crate::settings::{Settings, SettingsStore};
use crate::source;
use crate::source::types::{ArchiveParam, ArchiveResponse, ImageItem};
use anyhow::{anyhow, Result};
use reqwest::Client;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tokio::sync::{watch, Semaphore};

#[derive(Debug, Clone, Copy, Default)]
pub struct CacheStats {
    pub image_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct LocalImageEntry {
    pub url: String,
    pub original_path: PathBuf,
    pub cached_thumb: Option<PathBuf>,
}

#[derive(Clone)]
pub struct AppService {
    rt: Arc<Runtime>,
    client: Client,
    db: Database,
    settings: SettingsStore,
    updater: AutoUpdater,
    thumb_sem: Arc<Semaphore>,
}

impl AppService {
    /// Initialize lightweight service for the background tray daemon (runs periodic scheduler).
    pub fn init_daemon() -> Result<Self> {
        Self::init_inner(true, 1, 2)
    }

    /// Initialize service for the ephemeral `--ui` GUI child process (no duplicate scheduler).
    pub fn init_ui() -> Result<Self> {
        Self::init_inner(false, 2, 4)
    }

    fn init_inner(
        run_scheduler: bool,
        worker_threads: usize,
        max_blocking_threads: usize,
    ) -> Result<Self> {
        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(worker_threads)
                .max_blocking_threads(max_blocking_threads)
                .enable_all()
                .thread_name("dw-bg")
                .build()?,
        );

        let client = Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("DailyWallpaper/", env!("CARGO_PKG_VERSION"), " (GPUI)"))
            .build()?;

        let settings = SettingsStore::init_default()?;
        let db = Database::open_default()?;
        let updater = AutoUpdater::new(client.clone(), db.clone(), settings.clone());

        {
            let _guard = rt.enter();
            if run_scheduler {
                updater.clone().start();
            }
            spawn_settings_file_watcher(settings.clone());
        }

        Ok(Self {
            rt,
            client,
            db,
            settings,
            updater,
            thumb_sem: Arc::new(Semaphore::new(4)),
        })
    }

    pub fn settings(&self) -> Settings {
        self.settings.get()
    }

    pub fn update_settings(&self, mutate: impl FnOnce(&mut Settings)) -> Result<Settings> {
        self.settings.update(mutate)
    }

    pub fn set_auto_start(&self, enabled: bool) -> Result<Settings> {
        tracing::info!("设置开机自启: {enabled}");
        if !platform::set_start_at_login(enabled) {
            return Err(anyhow!("系统拒绝或无法更新开机自启设置"));
        }
        self.settings.update(|s| {
            s.auto_run_at_system_boot = enabled;
        })
    }

    pub fn subscribe_settings(&self) -> watch::Receiver<Settings> {
        self.settings.subscribe()
    }

    pub fn spawn_bg<F, T>(&self, fut: F) -> tokio::task::JoinHandle<T>
    where
        F: std::future::Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        self.rt.spawn(fut)
    }

    pub async fn fetch_today(&self) -> Result<ImageItem> {
        let src = self.settings.get().current_source;
        let started = Instant::now();
        let res = source::get_today(&self.client, src).await;
        match &res {
            Ok(_) => tracing::info!(
                "fetch_today ({}) 完成，耗时 {}ms",
                src.as_str(),
                started.elapsed().as_millis()
            ),
            Err(err) => tracing::warn!(
                "fetch_today ({}) 失败 ({}ms): {err}",
                src.as_str(),
                started.elapsed().as_millis()
            ),
        }
        res
    }

    pub async fn fetch_archive(&self, current_page: usize, page_size: usize) -> Result<ArchiveResponse> {
        let src = self.settings.get().current_source;
        let started = Instant::now();
        let res = source::get_archive(
            &self.client,
            src,
            ArchiveParam {
                current: current_page,
                page_size,
            },
        )
        .await;
        match &res {
            Ok(resp) => tracing::info!(
                "fetch_archive ({}, page={current_page}) 完成: {} 条，耗时 {}ms",
                src.as_str(),
                resp.items.len(),
                started.elapsed().as_millis()
            ),
            Err(err) => tracing::warn!(
                "fetch_archive ({}, page={current_page}) 失败 ({}ms): {err}",
                src.as_str(),
                started.elapsed().as_millis()
            ),
        }
        res
    }

    pub async fn resolve_thumbnail(&self, url: &str) -> Result<PathBuf> {
        let _permit = self.thumb_sem.acquire().await?;
        let orig = image_cache::get_or_download(&self.client, &self.db, url).await?;
        tokio::task::spawn_blocking(move || image_cache::get_or_create_thumbnail(&orig)).await?
    }

    pub async fn resolve_original(&self, url: &str) -> Result<PathBuf> {
        image_cache::get_or_download(&self.client, &self.db, url).await
    }

    pub fn cached_original_path(&self, url: &str) -> Option<PathBuf> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        let maybe_local = PathBuf::from(trimmed);
        if maybe_local.is_file() {
            return Some(maybe_local);
        }
        if let Ok(Some(rec)) = self.db.find_valid_by_url(trimmed) {
            let p = PathBuf::from(&rec.dir);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    pub async fn ensure_local_thumbnail(&self, original: PathBuf) -> Result<PathBuf> {
        if let Some(cached) = image_cache::existing_thumbnail_path(&original) {
            return Ok(cached);
        }
        let _permit = self.thumb_sem.acquire().await?;
        tokio::task::spawn_blocking(move || {
            image_cache::get_or_create_thumbnail(&original).or(Ok(original))
        })
        .await?
    }

    pub async fn list_local(&self, page: usize, limit: usize) -> Result<Vec<LocalImageEntry>> {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            let records = db.list_valid_paginated(page, limit)?;
            let mut out = Vec::with_capacity(records.len());
            for rec in records {
                let p = PathBuf::from(&rec.dir);
                if p.is_file() {
                    let cached_thumb = image_cache::existing_thumbnail_path(&p);
                    out.push(LocalImageEntry {
                        url: rec.url,
                        original_path: p,
                        cached_thumb,
                    });
                } else {
                    let _ = db.mark_invalid(rec.id);
                }
            }
            Ok(out)
        })
        .await?
    }

    pub async fn apply_wallpaper_now(&self, url: String) -> Result<()> {
        self.updater.apply_image_once(&url).await?;
        self.settings.update(|s| {
            s.current_image = url;
        })?;
        Ok(())
    }

    pub async fn delete_local_wallpaper(&self, url: String, original_path: PathBuf) -> Result<()> {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            if let Ok(Some(rec)) = db.find_valid_by_url(&url) {
                let _ = db.mark_invalid(rec.id);
            }
            if let Some(thumb) = image_cache::existing_thumbnail_path(&original_path) {
                let _ = std::fs::remove_file(thumb);
            }
            if original_path.is_file() {
                let _ = std::fs::remove_file(&original_path);
            }
            Ok(())
        })
        .await?
    }

    /// Compute total cached wallpaper count (valid files) and total bytes under `images/` and `thumbnails/`.
    pub async fn cache_stats(&self) -> Result<CacheStats> {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            let records = db.list_all_valid().unwrap_or_default();
            let image_count = records
                .iter()
                .filter(|r| PathBuf::from(&r.dir).is_file())
                .count();
            let total_bytes =
                dir_total_bytes(&config::images_dir()) + dir_total_bytes(&config::thumbnails_dir());
            Ok(CacheStats {
                image_count,
                total_bytes,
            })
        })
        .await?
    }

    /// Remove cached wallpapers beyond `keep_latest` most recent entries, always preserving
    /// the currently applied wallpaper. Returns the number of removed wallpapers.
    pub async fn prune_cache(&self, keep_latest: usize) -> Result<usize> {
        let db = self.db.clone();
        let current_image = self.settings.get().current_image;
        tokio::task::spawn_blocking(move || {
            let records = db.list_all_valid()?;
            let mut kept = 0usize;
            let mut removed = 0usize;

            for rec in records {
                let orig = PathBuf::from(&rec.dir);
                let is_current = !current_image.is_empty()
                    && (rec.url == current_image || rec.dir == current_image);

                if is_current {
                    if orig.is_file() {
                        kept += 1;
                    }
                    continue;
                }

                if orig.is_file() && kept < keep_latest {
                    kept += 1;
                    continue;
                }

                let _ = db.mark_invalid(rec.id);
                if let Some(thumb) = image_cache::existing_thumbnail_path(&orig) {
                    let _ = std::fs::remove_file(thumb);
                }
                if orig.is_file() {
                    let _ = std::fs::remove_file(&orig);
                    removed += 1;
                }
            }

            // Also clean up orphan thumbnails whose original file no longer exists
            let thumbs_dir = config::thumbnails_dir();
            if keep_latest == 0 {
                if let Ok(entries) = std::fs::read_dir(&thumbs_dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
            }

            Ok(removed)
        })
        .await?
    }
}

fn dir_total_bytes(dir: &std::path::Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            total += dir_total_bytes(&path);
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}

/// Polls `config.yml` mtime every second so the tray daemon and ephemeral `--ui`
/// process stay seamlessly synchronized with zero IPC overhead.
fn spawn_settings_file_watcher(store: SettingsStore) {
    tokio::spawn(async move {
        let path = store.path().to_path_buf();
        let mut last_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            let cur_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if cur_mtime != last_mtime {
                last_mtime = cur_mtime;
                if let Err(err) = store.reload_from_disk() {
                    tracing::warn!("重新读取配置失败: {err}");
                }
            }
        }
    });
}
