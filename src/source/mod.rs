pub mod bing;
pub mod spotlight;
pub mod types;
pub mod wallhaven;

use anyhow::Result;
use reqwest::Client;
use types::{ArchiveParam, ArchiveResponse, ImageItem, WallpaperSource};

pub async fn get_today(client: &Client, source: WallpaperSource) -> Result<ImageItem> {
    match source {
        WallpaperSource::Bing => bing::get_today(client).await,
        WallpaperSource::Spotlight => spotlight::get_today(client).await,
        WallpaperSource::Wallhaven => wallhaven::get_today(client).await,
    }
}

pub async fn get_archive(
    client: &Client,
    source: WallpaperSource,
    param: ArchiveParam,
) -> Result<ArchiveResponse> {
    match source {
        WallpaperSource::Bing => bing::get_archive(client, param).await,
        WallpaperSource::Spotlight => spotlight::get_archive(client, param).await,
        WallpaperSource::Wallhaven => wallhaven::get_archive(client, param).await,
    }
}
