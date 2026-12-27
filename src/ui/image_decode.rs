use anyhow::Result;
use gpui_kit::RenderImage;
use image::imageops::FilterType;
use std::path::Path;
use std::sync::Arc;

/// Decode an image from disk into a GPUI BGRA `RenderImage`, downscaling if it
/// exceeds `(max_w, max_h)` to keep GPU texture memory bounded.
pub fn decode_display_image(path: &Path, max_w: u32, max_h: u32) -> Result<Arc<RenderImage>> {
    let img = image::open(path)?;
    let resized = if img.width() > max_w || img.height() > max_h {
        img.resize(max_w, max_h, FilterType::Triangle)
    } else {
        img
    };
    let mut rgba = resized.to_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2); // RGBA -> BGRA for GPUI
    }
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}
