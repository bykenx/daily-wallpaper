use crate::source::types::{ArchiveParam, ArchiveResponse, ImageItem};
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::Deserialize;

const WALLHAVEN_SEARCH_URL: &str = "https://wallhaven.cc/api/v1/search";

#[derive(Debug, Deserialize)]
struct WallhavenResponse {
    #[serde(default)]
    data: Vec<WallhavenItem>,
    meta: Option<WallhavenMeta>,
}

#[derive(Debug, Deserialize)]
struct WallhavenItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    resolution: String,
    #[serde(default)]
    path: String,
    thumbs: WallhavenThumbs,
}

#[derive(Debug, Deserialize)]
struct WallhavenThumbs {
    #[serde(default)]
    large: String,
    #[serde(default)]
    original: String,
}

#[derive(Debug, Deserialize)]
struct WallhavenMeta {
    #[serde(default)]
    current_page: usize,
    #[serde(default)]
    last_page: usize,
    #[serde(default)]
    per_page: usize,
}

fn to_image_item(item: WallhavenItem) -> ImageItem {
    let thumb = if !item.thumbs.large.is_empty() {
        item.thumbs.large
    } else {
        item.thumbs.original
    };
    let title = if !item.resolution.is_empty() {
        format!("Wallhaven · {}", item.resolution)
    } else {
        format!("Wallhaven · {}", item.id)
    };

    ImageItem {
        name: title.clone(),
        url: item.path.clone(),
        url_p: thumb,
        url_hs: item.path,
        description: String::new(),
        copyright: title,
        copyright_link: item.url.clone(),
        source_link: item.url,
        author: String::new(),
        location: String::new(),
    }
}

pub async fn get_today(client: &Client) -> Result<ImageItem> {
    let res: WallhavenResponse = client
        .get(WALLHAVEN_SEARCH_URL)
        .query(&[
            ("categories", "100"),
            ("purity", "100"),
            ("ratios", "16x9,16x10"),
            ("atleast", "1920x1080"),
            ("sorting", "toplist"),
            ("topRange", "1d"),
            ("page", "1"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    res.data
        .into_iter()
        .next()
        .map(to_image_item)
        .ok_or_else(|| anyhow!("Wallhaven 未返回今日精选壁纸"))
}

pub async fn get_archive(client: &Client, param: ArchiveParam) -> Result<ArchiveResponse> {
    let page = param.current.max(1);
    let page_str = page.to_string();

    let res: WallhavenResponse = client
        .get(WALLHAVEN_SEARCH_URL)
        .query(&[
            ("categories", "100"),
            ("purity", "100"),
            ("ratios", "16x9,16x10"),
            ("atleast", "1920x1080"),
            ("sorting", "toplist"),
            ("topRange", "1M"),
            ("page", page_str.as_str()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let items: Vec<ImageItem> = res.data.into_iter().map(to_image_item).collect();
    let (current, last_page, page_size) = res
        .meta
        .map(|m| (m.current_page.max(page), m.last_page, m.per_page))
        .unwrap_or((page, page, items.len()));

    let end = items.is_empty() || current >= last_page;
    Ok(ArchiveResponse {
        items,
        end,
        current,
        page_size,
    })
}
