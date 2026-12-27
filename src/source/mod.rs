pub mod bing;
pub mod spotlight;
pub mod types;
pub mod wallhaven;

use anyhow::Result;
use reqwest::Client;
use types::{ArchiveParam, ArchiveResponse, ImageItem, SourceDescription};

pub fn descriptions() -> Vec<SourceDescription> {
    vec![
        SourceDescription {
            name: "bing",
            description: "Bing 每日壁纸",
            enabled: true,
        },
        SourceDescription {
            name: "spotlight",
            description: "Windows 聚焦",
            enabled: true,
        },
        SourceDescription {
            name: "wallhaven",
            description: "Wallhaven 精选",
            enabled: true,
        },
    ]
}

pub async fn get_today(client: &Client, source_name: &str) -> Result<ImageItem> {
    match source_name {
        "spotlight" => spotlight::get_today(client).await,
        "wallhaven" => wallhaven::get_today(client).await,
        _ => bing::get_today(client).await,
    }
}

pub async fn get_archive(
    client: &Client,
    source_name: &str,
    param: ArchiveParam,
) -> Result<ArchiveResponse> {
    match source_name {
        "spotlight" => spotlight::get_archive(client, param).await,
        "wallhaven" => wallhaven::get_archive(client, param).await,
        _ => bing::get_archive(client, param).await,
    }
}
