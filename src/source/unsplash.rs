use crate::source::types::{ArchiveParam, ArchiveResponse, ImageItem};
use anyhow::{anyhow, Result};
use reqwest::Client;
use scraper::{Html, Selector};
use serde::Deserialize;

const ARCHIVE_URL: &str = "https://unsplash.com/napi/topics/wallpapers/photos";

#[derive(Debug, Deserialize)]
struct UnsplashPhoto {
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    alt_description: Option<String>,
    urls: UnsplashUrls,
    links: UnsplashLinks,
    user: UnsplashUser,
}

#[derive(Debug, Deserialize)]
struct UnsplashUrls {
    #[serde(default)]
    raw: String,
    #[serde(default)]
    regular: String,
    #[serde(default)]
    thumb: String,
}

#[derive(Debug, Deserialize)]
struct UnsplashLinks {
    #[serde(default)]
    html: String,
    #[serde(default)]
    self_link: String,
}

#[derive(Debug, Deserialize)]
struct UnsplashUser {
    #[serde(default)]
    username: String,
}

pub async fn get_today(client: &Client) -> Result<ImageItem> {
    let html_text = client
        .get("https://unsplash.com/")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    if let Some(item) = parse_editorial_hero(&html_text) {
        return Ok(item);
    }

    // Fallback: use first wallpaper from Unsplash wallpapers topic
    let archive = get_archive(
        client,
        ArchiveParam {
            current: 1,
            page_size: 1,
        },
    )
    .await?;

    archive
        .items
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Unsplash 未返回今日壁纸"))
}

fn parse_editorial_hero(html_text: &str) -> Option<ImageItem> {
    let doc = Html::parse_document(html_text);
    let sel = Selector::parse("div[data-test='editorial-route'] picture source").ok()?;

    let mut url = String::new();
    let mut url_hs = String::new();
    let mut url_p = String::new();

    for elem in doc.select(&sel) {
        let media = elem.value().attr("media").unwrap_or_default();
        let srcset = elem.value().attr("srcset").unwrap_or_default();
        if srcset.is_empty() {
            continue;
        }
        if media.contains("(min-width: 6400px)") {
            url_hs = srcset.to_string();
        } else if media.contains("(min-width: 2000px)") {
            url = srcset.to_string();
        } else if media.contains("(min-width: 200px)") {
            url_p = srcset.to_string();
        }
    }

    if url.is_empty() && url_hs.is_empty() {
        return None;
    }

    Some(ImageItem {
        url,
        url_p,
        url_hs,
        ..Default::default()
    })
}

pub async fn get_archive(client: &Client, param: ArchiveParam) -> Result<ArchiveResponse> {
    let page = param.current.max(1);
    let per_page = if param.page_size == 0 {
        8
    } else {
        param.page_size
    };

    let photos: Vec<UnsplashPhoto> = client
        .get(ARCHIVE_URL)
        .query(&[("page", page.to_string()), ("per_page", per_page.to_string())])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let items: Vec<ImageItem> = photos
        .into_iter()
        .map(|photo| {
            let desc = photo
                .description
                .or(photo.alt_description)
                .unwrap_or_default();
            ImageItem {
                name: String::new(),
                url: photo.urls.regular,
                url_p: photo.urls.thumb,
                url_hs: photo.urls.raw,
                description: desc,
                copyright: String::new(),
                copyright_link: String::new(),
                source_link: if !photo.links.html.is_empty() {
                    photo.links.html
                } else {
                    photo.links.self_link
                },
                author: photo.user.username,
                location: String::new(),
            }
        })
        .collect();

    let end = items.is_empty();
    Ok(ArchiveResponse {
        items,
        end,
        current: page,
        page_size: per_page,
    })
}
