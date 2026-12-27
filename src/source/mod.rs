pub mod bing;
pub mod types;
pub mod unsplash;

use anyhow::{anyhow, Result};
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
            name: "unsplash",
            description: "Unsplash",
            enabled: true,
        },
    ]
}

pub async fn get_today(client: &Client, source_name: &str) -> Result<ImageItem> {
    match source_name {
        "" | "bing" => bing::get_today(client).await,
        "unsplash" => unsplash::get_today(client).await,
        other => Err(anyhow!("未知壁纸源: {other}")),
    }
}

pub async fn get_archive(
    client: &Client,
    source_name: &str,
    param: ArchiveParam,
) -> Result<ArchiveResponse> {
    match source_name {
        "" | "bing" => bing::get_archive(client, param).await,
        "unsplash" => unsplash::get_archive(client, param).await,
        other => Err(anyhow!("未知壁纸源: {other}")),
    }
}
