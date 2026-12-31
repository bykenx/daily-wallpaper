use crate::ui::palette::AppPalette;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, relative, AnyElement, FontWeight, SharedString};

pub(super) fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub(super) fn render_settings_group(
    title: &'static str,
    palette: AppPalette,
    rows: Vec<AnyElement>,
) -> impl IntoElement {
    let mut group_box = div()
        .w_full()
        .rounded(px(12.0))
        .bg(palette.card_bg)
        .border_1()
        .border_color(palette.card_border)
        .flex()
        .flex_col();

    let count = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        group_box = group_box.child(row);
        if idx + 1 < count {
            group_box = group_box.child(div().mx(px(16.0)).h(px(1.0)).bg(palette.hairline));
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .px(px(4.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text_muted)
                .child(title),
        )
        .child(group_box)
}

pub(super) fn render_settings_row(
    title: &'static str,
    desc: Option<SharedString>,
    palette: AppPalette,
    control: AnyElement,
) -> impl IntoElement {
    div()
        .px(px(16.0))
        .py(px(13.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text_primary)
                        .child(title),
                )
                .when_some(desc, |this, d| {
                    this.child(
                        div()
                            .text_xs()
                            .line_height(relative(1.35))
                            .text_color(palette.text_muted)
                            .child(d),
                    )
                }),
        )
        .child(control)
}

pub(super) fn render_settings_stacked_row(
    title: &'static str,
    desc: Option<SharedString>,
    palette: AppPalette,
    control: AnyElement,
) -> impl IntoElement {
    div()
        .px(px(16.0))
        .py(px(13.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text_primary)
                        .child(title),
                )
                .when_some(desc, |this, d| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(palette.text_muted)
                            .child(d),
                    )
                }),
        )
        .child(control)
}
