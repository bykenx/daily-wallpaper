use crate::source::types::{ArchiveParam, ArchiveResponse, ImageItem};
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::Deserialize;

const SPOTLIGHT_URL: &str = "https://fd.api.iris.microsoft.com/v4/api/selection";

#[derive(Debug, Deserialize)]
struct SpotlightEnvelope {
    batchrsp: Option<BatchRsp>,
}

#[derive(Debug, Deserialize)]
struct BatchRsp {
    #[serde(default)]
    items: Vec<BatchItem>,
}

#[derive(Debug, Deserialize)]
struct BatchItem {
    #[serde(default)]
    item: String,
}

#[derive(Debug, Deserialize)]
struct InnerItem {
    ad: Option<SpotlightAd>,
}

#[derive(Debug, Deserialize)]
struct SpotlightAd {
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    copyright: String,
    #[serde(rename = "landscapeImage")]
    landscape_image: Option<ImageAsset>,
    #[serde(rename = "iconHoverText")]
    icon_hover_text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ImageAsset {
    #[serde(default)]
    asset: String,
}

async fn fetch_batch(client: &Client, count: usize) -> Result<Vec<ImageItem>> {
    let bcnt = count.clamp(1, 4).to_string();
    let envelope: SpotlightEnvelope = client
        .get(SPOTLIGHT_URL)
        .query(&[
            ("placement", "88000820"),
            ("bcnt", bcnt.as_str()),
            ("country", "CN"),
            ("locale", "zh-CN"),
            ("fmt", "json"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let raw_items = envelope
        .batchrsp
        .map(|b| b.items)
        .unwrap_or_default();

    let mut out = Vec::new();
    for entry in raw_items {
        if entry.item.trim().is_empty() {
            continue;
        }
        let Ok(parsed) = serde_json::from_str::<InnerItem>(&entry.item) else {
            continue;
        };
        let Some(ad) = parsed.ad else {
            continue;
        };
        let url = ad
            .landscape_image
            .map(|img| img.asset)
            .unwrap_or_default();
        if url.trim().is_empty() {
            continue;
        }

        let title = if !ad.title.trim().is_empty() {
            ad.title.trim().to_string()
        } else {
            ad.icon_hover_text
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_string()
        };

        let copyright = if !title.is_empty() && !ad.copyright.trim().is_empty() {
            format!("{title} ({})", ad.copyright.trim())
        } else if !title.is_empty() {
            title.clone()
        } else {
            ad.copyright.trim().to_string()
        };

        out.push(ImageItem {
            name: title,
            url: url.clone(),
            url_p: String::new(),
            url_hs: url,
            description: ad.description.trim().to_string(),
            copyright,
            copyright_link: String::new(),
            source_link: String::new(),
            author: String::new(),
            location: String::new(),
        });
    }

    Ok(out)
}

pub async fn get_today(client: &Client) -> Result<ImageItem> {
    let items = fetch_batch(client, 1).await?;
    items
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Windows 聚焦未返回壁纸"))
}

pub async fn get_archive(client: &Client, param: ArchiveParam) -> Result<ArchiveResponse> {
    let items = fetch_batch(client, 4).await?;
    let end = items.is_empty();
    Ok(ArchiveResponse {
        items,
        end,
        current: param.current.max(1),
        page_size: 4,
    })
}
