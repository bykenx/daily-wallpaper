pub mod auto_updater;
pub mod image_cache;

use crate::db::Database;
use crate::service::auto_updater::AutoUpdater;
use crate::settings::{FieldChanged, Settings, SettingsEvent, SettingsPatch, SettingsStore};
use crate::source;
use crate::source::types::{ArchiveParam, ArchiveResponse, ImageItem};
use anyhow::Result;
use reqwest::Client;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::{broadcast, Semaphore};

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
    pub fn init() -> Result<Self> {
        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .thread_name("dw-bg")
                .build()?,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("DailyWallpaper/0.3 (GPUI)")
            .build()?;

        let settings = SettingsStore::init_default()?;
        let db = Database::open_default()?;
        let updater = AutoUpdater::new(client.clone(), db.clone(), settings.clone());

        {
            let _guard = rt.enter();
            updater.clone().start();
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

    pub fn update_settings(&self, patch: SettingsPatch) -> Result<(Settings, FieldChanged)> {
        self.settings.update(patch)
    }

    pub fn subscribe_settings(&self) -> broadcast::Receiver<SettingsEvent> {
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
        let current = self.settings.get();
        source::get_today(&self.client, current.effective_source()).await
    }

    pub async fn fetch_archive(&self, current_page: usize, page_size: usize) -> Result<ArchiveResponse> {
        let current = self.settings.get();
        source::get_archive(
            &self.client,
            current.effective_source(),
            ArchiveParam {
                current: current_page,
                page_size,
            },
        )
        .await
    }

    pub async fn resolve_thumbnail(&self, url: &str) -> Result<PathBuf> {
        let _permit = self.thumb_sem.acquire().await?;
        let orig = image_cache::get_or_download(&self.client, &self.db, url).await?;
        tokio::task::spawn_blocking(move || image_cache::get_or_create_thumbnail(&orig)).await?
    }

    pub async fn resolve_original(&self, url: &str) -> Result<PathBuf> {
        image_cache::get_or_download(&self.client, &self.db, url).await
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
        self.settings.update_with_applied_image(SettingsPatch {
            current_image: Some(url),
            ..Default::default()
        })?;
        Ok(())
    }
}
