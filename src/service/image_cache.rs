use crate::config;
use crate::db::Database;
use anyhow::{anyhow, Result};
use chrono::Local;
use image::imageops::FilterType;
use reqwest::Client;
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Path, PathBuf};

pub async fn get_or_download(client: &Client, db: &Database, url: &str) -> Result<PathBuf> {
    if url.trim().is_empty() {
        return Err(anyhow!("图片地址为空"));
    }

    // If it's already a local file path, return directly
    let maybe_local = PathBuf::from(url);
    if maybe_local.is_file() {
        return Ok(maybe_local);
    }

    if let Some(record) = db.find_valid_by_url(url)? {
        let p = PathBuf::from(&record.dir);
        if p.is_file() {
            return Ok(p);
        }
        let _ = db.mark_invalid(record.id);
    }

    let response = client.get(url).send().await?.error_for_status()?;
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = response.bytes().await?;

    let suffix = detect_suffix(&content_type, &bytes)
        .ok_or_else(|| anyhow!("不支持的图片格式: {content_type}"))?;

    let mut hasher = Sha1::new();
    hasher.update(url.as_bytes());
    let short_hash = hex::encode(hasher.finalize())[..7].to_string();
    let timestamp = Local::now().format("%Y%m%d%H%M");
    let file_name = format!("{timestamp}_{short_hash}{suffix}");

    let dir = config::images_dir();
    fs::create_dir_all(&dir)?;
    let file_path = dir.join(file_name);
    fs::write(&file_path, &bytes)?;

    db.insert_image(url, &file_path.to_string_lossy(), &short_hash)?;
    Ok(file_path)
}

pub fn existing_thumbnail_path(original: &Path) -> Option<PathBuf> {
    let stem = original
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("thumb");
    let thumb_path = config::thumbnails_dir().join(format!("{stem}.jpg"));
    if thumb_path.is_file() {
        Some(thumb_path)
    } else {
        None
    }
}

pub fn get_or_create_thumbnail(original: &Path) -> Result<PathBuf> {
    let stem = original
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("thumb");
    let thumb_dir = config::thumbnails_dir();
    fs::create_dir_all(&thumb_dir)?;
    let thumb_path = thumb_dir.join(format!("{stem}.jpg"));
    if thumb_path.is_file() {
        return Ok(thumb_path);
    }

    let img = image::open(original)?;
    let resized = if img.width() > 640 {
        img.resize(640, 400, FilterType::Triangle)
    } else {
        img
    };
    resized.to_rgb8().save(&thumb_path)?;
    Ok(thumb_path)
}

pub fn get_or_create_blurred_bg(original: &Path) -> Result<PathBuf> {
    let stem = original
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("bg");
    let blur_dir = config::blur_dir();
    fs::create_dir_all(&blur_dir)?;
    let blur_path = blur_dir.join(format!("{stem}_blur.jpg"));
    if blur_path.is_file() {
        return Ok(blur_path);
    }

    let img = image::open(original)?;
    let small = img.resize(160, 100, FilterType::Triangle);
    let blurred = small.blur(8.0);
    blurred.to_rgb8().save(&blur_path)?;
    Ok(blur_path)
}

fn detect_suffix(content_type: &str, bytes: &[u8]) -> Option<&'static str> {
    if content_type.contains("image/png") {
        return Some(".png");
    }
    if content_type.contains("image/jpeg") || content_type.contains("image/jpg") {
        return Some(".jpg");
    }
    if content_type.contains("image/webp") {
        return Some(".webp");
    }
    // Fallback to magic bytes
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some(".png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(".jpg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(".webp")
    } else {
        None
    }
}
