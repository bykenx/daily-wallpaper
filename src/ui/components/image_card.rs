use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, hsla, img, px, relative, AnyElement, App, ElementId, FontWeight, Hsla, MouseButton,
    ObjectFit, SharedString, Window,
};
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone)]
pub struct WallpaperCardData {
    pub id: String,
    pub caption: String,
    pub thumb_path: Option<PathBuf>,
    pub is_current: bool,
    pub applying: bool,
}

/// Extract clean primary title by stripping trailing copyright parentheses like "(© ...)".
pub fn short_card_title(caption: &str) -> String {
    let trimmed = caption.trim();
    for marker in [" (©", "(©", " （©", "（©"] {
        if let Some(idx) = trimmed.find(marker) {
            let head = trimmed[..idx].trim();
            if !head.is_empty() {
                return head.to_string();
            }
        }
    }
    trimmed.to_string()
}

/// Extract copyright portion if present (e.g. "© Author / Source").
pub fn extract_copyright(caption: &str) -> Option<String> {
    let trimmed = caption.trim();
    for (open, close) in [("(©", ")"), ("（©", "）")] {
        if let Some(start) = trimmed.find(open) {
            let rest = &trimmed[start + open.len()..];
            let body = rest.strip_suffix(close).unwrap_or(rest).trim();
            if !body.is_empty() {
                return Some(format!("© {body}"));
            }
        }
    }
    None
}

/// Unified rounded image frame used across cards, Today hero, and sidebar preview.
/// Renders the image with native GPU rounded corners and paints a crisp border ring on top
/// so corners never bleed or clip inconsistently.
pub fn render_rounded_image(
    path: Option<&PathBuf>,
    radius: f32,
    border_color: Hsla,
    placeholder: AnyElement,
) -> impl IntoElement {
    div()
        .relative()
        .size_full()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(hsla(220.0 / 360.0, 0.14, 0.93, 1.0))
        .child(if let Some(p) = path {
            img(p.clone())
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(radius))
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            placeholder
        })
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border_1()
                .border_color(border_color),
        )
}

pub fn render_wallpaper_card(
    data: &WallpaperCardData,
    height_px: f32,
    on_preview: Rc<dyn Fn(&mut Window, &mut App)>,
    on_apply: Rc<dyn Fn(&mut Window, &mut App)>,
) -> impl IntoElement {
    let card_id = ElementId::Name(SharedString::from(format!("card-{}", data.id)));
    let title_id = ElementId::Name(SharedString::from(format!("title-{}", data.id)));
    let btn_id = ElementId::Name(SharedString::from(format!("apply-{}", data.id)));
    let full_caption = data.caption.trim().to_string();
    let short_title = short_card_title(&full_caption);
    let has_caption = !full_caption.is_empty();
    let is_current = data.is_current;
    let applying = data.applying;

    let border_color = if is_current {
        hsla(211.0 / 360.0, 0.95, 0.52, 0.95)
    } else {
        hsla(220.0 / 360.0, 0.14, 0.86, 0.9)
    };

    let action_btn = div()
        .flex_shrink_0()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .child(
            Button::new(btn_id)
                .primary()
                .xsmall()
                .loading(applying)
                .icon(Icon::new(IconName::Check))
                .label(if is_current { "已应用" } else { "设为壁纸" })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_apply(window, cx);
                }),
        );

    let placeholder = div()
        .size_full()
        .rounded(px(12.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .text_color(hsla(220.0 / 360.0, 0.10, 0.50, 1.0))
        .child(Spinner::new().with_size(Size::Small))
        .child(div().text_xs().child("加载预览中..."))
        .into_any_element();

    div()
        .id(card_id)
        .group("wallpaper-card")
        .cursor_pointer()
        .relative()
        .w_full()
        .h(px(height_px))
        .rounded(px(12.0))
        .on_click(move |_, window, cx| {
            on_preview(window, cx);
        })
        .child(render_rounded_image(
            data.thumb_path.as_ref(),
            12.0,
            border_color,
            placeholder,
        ))
        // Active badge (always subtle & unobtrusive)
        .when(is_current, |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(8.0))
                    .left(px(8.0))
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded_full()
                    .bg(hsla(211.0 / 360.0, 0.95, 0.50, 0.92))
                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .child("当前壁纸"),
            )
        })
        // Hover-reveal bottom overlay (clean unobstructed photo when idle; visible while applying)
        .child(if has_caption {
            let tooltip_text = full_caption.clone();
            div()
                .absolute()
                .left(px(1.0))
                .right(px(1.0))
                .bottom(px(1.0))
                .rounded_b(px(11.0))
                .px(px(12.0))
                .py(px(10.0))
                .bg(hsla(222.0 / 360.0, 0.42, 0.08, 0.72))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .when(!applying, |this| {
                    this.opacity(0.0)
                        .group_hover("wallpaper-card", |s| s.opacity(1.0))
                })
                .child(
                    div()
                        .id(title_id)
                        .flex_1()
                        .min_w_0()
                        .pr(px(4.0))
                        .line_clamp(1)
                        .text_ellipsis()
                        .text_xs()
                        .line_height(relative(1.35))
                        .text_color(hsla(0.0, 0.0, 1.0, 0.95))
                        .tooltip(move |window, cx| {
                            Tooltip::new(tooltip_text.clone()).build(window, cx)
                        })
                        .child(short_title),
                )
                .child(action_btn)
                .into_any_element()
        } else {
            div()
                .absolute()
                .right(px(10.0))
                .bottom(px(10.0))
                .when(!applying, |this| {
                    this.opacity(0.0)
                        .group_hover("wallpaper-card", |s| s.opacity(1.0))
                })
                .child(action_btn)
                .into_any_element()
        })
}
