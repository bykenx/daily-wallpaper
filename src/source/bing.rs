use crate::source::types::{ArchiveParam, ArchiveResponse, ImageItem};
use anyhow::{anyhow, Result};
use jiff::Timestamp;
use reqwest::Client;
use serde::Deserialize;

const URL_BASE: &str = "https://cn.bing.com/HPImageArchive.aspx";
const IMAGE_URL_PREFIX: &str = "https://cn.bing.com";
const NORMAL_WIDTH: u32 = 1920;
const NORMAL_HEIGHT: u32 = 1080;
const UHD_WIDTH: u32 = 3840;
const UHD_HEIGHT: u32 = 2160;

#[derive(Debug, Deserialize)]
struct BingResponse {
    images: Vec<BingImage>,
}

#[derive(Debug, Deserialize)]
struct BingImage {
    #[serde(default)]
    url: String,
    #[serde(default)]
    urlbase: String,
    #[serde(default)]
    copyright: String,
    #[serde(default)]
    copyrightlink: String,
    #[serde(default)]
    title: String,
}

pub async fn get_today(client: &Client) -> Result<ImageItem> {
    let ts = Timestamp::now().as_second();
    let res: BingResponse = client
        .get(URL_BASE)
        .query(&[
            ("format", "js"),
            ("idx", "0"),
            ("n", "1"),
            ("nc", &ts.to_string()),
            ("pid", "hp"),
            ("uhd", "1"),
            ("uhdwidth", &UHD_WIDTH.to_string()),
            ("uhdheight", &UHD_HEIGHT.to_string()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let first = res
        .images
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Bing 未返回今日壁纸"))?;
    Ok(build_image_item(first))
}

pub async fn get_archive(client: &Client, _param: ArchiveParam) -> Result<ArchiveResponse> {
    let ts = Timestamp::now().as_second();
    let res: BingResponse = client
        .get(URL_BASE)
        .query(&[
            ("format", "js"),
            ("idx", "1"),
            ("n", "8"),
            ("nc", &ts.to_string()),
            ("pid", "hp"),
            ("uhd", "1"),
            ("uhdwidth", &UHD_WIDTH.to_string()),
            ("uhdheight", &UHD_HEIGHT.to_string()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let items = res.images.into_iter().map(build_image_item).collect();
    Ok(ArchiveResponse {
        items,
        end: true,
        current: 0,
        page_size: 8,
    })
}

fn build_image_item(item: BingImage) -> ImageItem {
    let normal_path = format!("{}_{}x{}.jpg", item.urlbase, NORMAL_WIDTH, NORMAL_HEIGHT);
    ImageItem {
        name: item.title,
        url: format!("{IMAGE_URL_PREFIX}{normal_path}"),
        url_p: String::new(),
        url_hs: format!("{IMAGE_URL_PREFIX}{}", item.url),
        description: String::new(),
        copyright: item.copyright,
        copyright_link: item.copyrightlink,
        source_link: String::new(),
        author: String::new(),
        location: String::new(),
    }
}
