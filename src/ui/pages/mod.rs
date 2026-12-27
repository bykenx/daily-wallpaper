pub mod gallery;
pub mod home;
pub mod local;
pub mod settings;

use crate::ui::components::image_card::{render_wallpaper_card, WallpaperCardData};
use crate::ui::palette::AppPalette;
use crate::ui::preview::{PreviewRequest, PreviewSession};
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, AnyElement, App, Window};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

pub struct GridSelectionState<'a> {
    pub select_mode: bool,
    pub selected_ids: &'a HashSet<String>,
}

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

pub fn entries_to_preview_session(entries: &[GalleryEntry], index: usize) -> PreviewSession {
    let items = entries
        .iter()
        .map(|entry| PreviewRequest {
            apply_url: entry.apply_url.clone(),
            caption: entry.caption.clone(),
            thumb_path: entry.thumb_path.clone(),
            original_path: entry.original_path.clone(),
        })
        .collect();
    PreviewSession { items, index }
}

pub fn format_time_for_input(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 5 {
        trimmed[..5].to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Copy)]
pub struct GalleryLayout {
    pub columns: usize,
    pub card_height: f32,
}

const SIDEBAR_WIDTH: f32 = 210.0;
const CONTENT_HPADDING: f32 = 40.0;
const GRID_GAP: f32 = 14.0;

pub fn compute_gallery_layout(window: &Window) -> GalleryLayout {
    let viewport_w: f32 = window.viewport_size().width.into();
    let grid_w = (viewport_w - SIDEBAR_WIDTH - CONTENT_HPADDING).max(320.0);
    let columns: usize = if grid_w >= 1220.0 {
        4
    } else if grid_w >= 820.0 {
        3
    } else {
        2
    };
    let total_gap = GRID_GAP * (columns.saturating_sub(1) as f32);
    let card_w = ((grid_w - total_gap) / columns as f32).max(160.0);
    let card_height = (card_w * 9.0 / 16.0).round();
    GalleryLayout {
        columns,
        card_height,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_gallery_grid(
    entries: &[GalleryEntry],
    current_image: &str,
    applying_urls: &HashMap<String, bool>,
    selection: Option<GridSelectionState<'_>>,
    layout: GalleryLayout,
    palette: AppPalette,
    empty_text: &'static str,
    loading: bool,
    end: bool,
    load_more_id: &'static str,
    make_extra_actions: impl Fn(&GalleryEntry) -> Vec<AnyElement>,
    make_on_preview: impl Fn(usize) -> Rc<dyn Fn(&mut Window, &mut App)>,
    make_on_apply: impl Fn(&GalleryEntry) -> Rc<dyn Fn(&mut Window, &mut App)>,
    on_load_more: Rc<dyn Fn(&mut Window, &mut App)>,
) -> impl IntoElement {
    let cols = layout.columns.max(2);
    let card_height = layout.card_height;

    let mut rows = Vec::new();
    for (row_idx, chunk) in entries.chunks(cols).enumerate() {
        let mut row = div().flex().gap(px(GRID_GAP)).w_full();
        for (col_idx, entry) in chunk.iter().enumerate() {
            let global_idx = row_idx * cols + col_idx;
            let selectable = selection.as_ref().map(|s| s.select_mode).unwrap_or(false);
            let selected = selection
                .as_ref()
                .map(|s| s.selected_ids.contains(&entry.id))
                .unwrap_or(false);

            let card_data = WallpaperCardData {
                id: entry.id.clone(),
                caption: entry.caption.clone(),
                thumb_path: entry.thumb_path.clone(),
                is_current: !entry.apply_url.is_empty() && current_image == entry.apply_url,
                applying: applying_urls.get(&entry.apply_url).copied().unwrap_or(false),
                selectable,
                selected,
            };
            let extra_actions = make_extra_actions(entry);
            let on_preview = make_on_preview(global_idx);
            let on_apply = make_on_apply(entry);
            row = row.child(
                div().flex_1().min_w_0().child(render_wallpaper_card(
                    &card_data,
                    card_height,
                    palette,
                    extra_actions,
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
                    .bg(palette.card_bg)
                    .border_1()
                    .border_color(palette.card_border)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .text_color(palette.text_muted)
                    .child(Icon::new(AssetIcon::Images).with_size(Size::Large))
                    .child(div().text_sm().child(empty_text)),
            )
        })
        .children(rows)
        .when(loading || (!end && !entries.is_empty()), |this| {
            this.child(
                div()
                    .w_full()
                    .py(px(10.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if loading {
                        div()
                            .text_color(palette.text_muted)
                            .child(Spinner::new().with_size(Size::Small))
                            .into_any_element()
                    } else {
                        Button::new(load_more_id)
                            .small()
                            .label("加载更多")
                            .on_click(move |_, window, cx| on_load_more(window, cx))
                            .into_any_element()
                    }),
            )
        })
}
