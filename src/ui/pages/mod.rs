pub mod gallery;
pub mod home;
pub mod local;
pub mod settings;

use crate::source;
use crate::ui::components::image_card::{render_wallpaper_card, WallpaperCardData};
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{div, hsla, px, App, Window};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    More,
    Local,
}

#[derive(Clone)]
pub struct GalleryEntry {
    pub id: String,
    pub apply_url: String,
    pub preview_url: String,
    pub caption: String,
    pub thumb_path: Option<PathBuf>,
    pub original_path: Option<PathBuf>,
}

pub fn source_display_name(name: &str) -> String {
    source::descriptions()
        .into_iter()
        .find(|d| d.name == name)
        .map(|d| d.description.to_string())
        .unwrap_or_else(|| {
            if name.is_empty() {
                "Bing 每日壁纸".to_string()
            } else {
                name.to_string()
            }
        })
}

pub fn format_time_for_input(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 5 {
        trimmed[..5].to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn compute_gallery_columns(window: &Window) -> usize {
    let viewport_w: f32 = window.viewport_size().width.into();
    let content_w = (viewport_w - 210.0).max(400.0);
    if content_w >= 860.0 {
        3
    } else {
        2
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_gallery_grid(
    entries: &[GalleryEntry],
    current_image: &str,
    applying_urls: &HashMap<String, bool>,
    columns: usize,
    empty_text: &'static str,
    loading: bool,
    end: bool,
    load_more_id: &'static str,
    make_on_preview: impl Fn(&GalleryEntry) -> Rc<dyn Fn(&mut Window, &mut App)>,
    make_on_apply: impl Fn(&GalleryEntry) -> Rc<dyn Fn(&mut Window, &mut App)>,
    on_load_more: Rc<dyn Fn(&mut Window, &mut App)>,
) -> impl IntoElement {
    let cols = columns.max(2);
    let card_height = if cols >= 3 { 195.0 } else { 235.0 };

    let mut rows = Vec::new();
    for chunk in entries.chunks(cols) {
        let mut row = div().flex().gap(px(14.0)).w_full();
        for entry in chunk {
            let card_data = WallpaperCardData {
                id: entry.id.clone(),
                caption: entry.caption.clone(),
                thumb_path: entry.thumb_path.clone(),
                is_current: !entry.apply_url.is_empty() && current_image == entry.apply_url,
                applying: applying_urls.get(&entry.apply_url).copied().unwrap_or(false),
            };
            let on_preview = make_on_preview(entry);
            let on_apply = make_on_apply(entry);
            row = row.child(
                div().flex_1().min_w_0().child(render_wallpaper_card(
                    &card_data,
                    card_height,
                    on_preview,
                    on_apply,
                )),
            );
        }
        for _ in chunk.len()..cols {
            row = row.child(div().flex_1().min_w_0());
        }
        rows.push(row);
    }

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .when(entries.is_empty() && !loading, |this| {
            this.child(
                div()
                    .w_full()
                    .h(px(280.0))
                    .rounded(px(12.0))
                    .bg(hsla(220.0 / 360.0, 0.16, 0.96, 1.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                    .child(empty_text),
            )
        })
        .children(rows)
        .child(
            div()
                .w_full()
                .py(px(10.0))
                .flex()
                .items_center()
                .justify_center()
                .child(if loading {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                        .child(Spinner::new().with_size(Size::Small))
                        .child("加载中...")
                        .into_any_element()
                } else if !end && !entries.is_empty() {
                    Button::new(load_more_id)
                        .small()
                        .label("加载更多")
                        .on_click(move |_, window, cx| on_load_more(window, cx))
                        .into_any_element()
                } else if !entries.is_empty() {
                    div()
                        .text_xs()
                        .text_color(hsla(220.0 / 360.0, 0.10, 0.56, 1.0))
                        .child("已显示全部内容")
                        .into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
}
