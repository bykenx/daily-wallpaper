use crate::ui::palette::AppPalette;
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
    pub selectable: bool,
    pub selected: bool,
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
/// Uses `absolute().inset_0().size_full()` so GPUI's `img` never overflows its container's
/// height due to intrinsic 16:9 aspect ratio, and paints a crisp 1px border ring on top.
pub fn render_rounded_image(
    path: Option<&PathBuf>,
    radius: f32,
    border_color: Hsla,
    placeholder_bg: Hsla,
    placeholder: AnyElement,
) -> impl IntoElement {
    div()
        .relative()
        .size_full()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(placeholder_bg)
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

/// Render a compact `24px`-high action button inside the unified card hover pill bar.
pub fn render_card_action_icon(
    id: SharedString,
    icon: IconName,
    tooltip: &'static str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .w(px(24.0))
        .h(px(24.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .text_color(hsla(0.0, 0.0, 1.0, 0.88))
        .hover(|s| {
            s.bg(hsla(0.0, 0.0, 1.0, 0.16))
                .text_color(hsla(0.0, 0.0, 1.0, 1.0))
        })
        .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
        .child(Icon::new(icon).with_size(Size::XSmall))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn render_wallpaper_card(
    data: &WallpaperCardData,
    height_px: f32,
    palette: AppPalette,
    extra_actions: Vec<AnyElement>,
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
    let selectable = data.selectable;
    let selected = data.selected;

    let border_color = if selectable && selected {
        palette.accent
    } else if !selectable && is_current {
        palette.accent
    } else {
        palette.card_border
    };

    let apply_btn = div()
        .id(btn_id)
        .cursor_pointer()
        .h(px(24.0))
        .px(px(9.0))
        .rounded(px(6.0))
        .bg(if is_current {
            hsla(0.0, 0.0, 1.0, 0.12)
        } else {
            hsla(0.0, 0.0, 1.0, 0.22)
        })
        .hover(move |s| {
            s.bg(if is_current {
                hsla(0.0, 0.0, 1.0, 0.20)
            } else {
                hsla(0.0, 0.0, 1.0, 0.34)
            })
        })
        .flex()
        .items_center()
        .gap(px(4.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if is_current {
            hsla(0.0, 0.0, 1.0, 0.85)
        } else {
            hsla(0.0, 0.0, 1.0, 1.0)
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            if !applying {
                on_apply(window, cx);
            }
        })
        .child(if applying {
            Spinner::new().with_size(Size::XSmall).into_any_element()
        } else {
            Icon::new(IconName::Check)
                .with_size(Size::XSmall)
                .into_any_element()
        })
        .child(if is_current { "已应用" } else { "设为壁纸" });

    let actions_bar = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .children(extra_actions)
        .child(apply_btn);

    let placeholder = div()
        .size_full()
        .rounded(px(12.0))
        .flex()
        .items_center()
        .justify_center()
        .text_color(palette.text_muted)
        .child(Spinner::new().with_size(Size::Small))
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
            palette.placeholder_bg,
            placeholder,
        ))
        .when(selectable && selected, |this| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(12.0))
                    .bg(hsla(211.0 / 360.0, 0.90, 0.52, 0.16))
                    .border_2()
                    .border_color(palette.accent),
            )
        })
        .when(selectable, |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(8.0))
                    .left(px(8.0))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded_full()
                    .bg(if selected {
                        palette.accent
                    } else {
                        hsla(222.0 / 360.0, 0.42, 0.08, 0.58)
                    })
                    .border_1()
                    .border_color(if selected {
                        palette.accent
                    } else {
                        hsla(0.0, 0.0, 1.0, 0.72)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                    .when(selected, |c| {
                        c.child(Icon::new(IconName::Check).with_size(Size::XSmall))
                    }),
            )
        })
        .when(!selectable && is_current, |this| {
            let badge_id = ElementId::Name(SharedString::from(format!("current-badge-{}", data.id)));
            this.child(
                div()
                    .id(badge_id)
                    .absolute()
                    .top(px(8.0))
                    .left(px(8.0))
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded_full()
                    .bg(palette.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                    .tooltip(|window, cx| Tooltip::new("当前桌面壁纸").build(window, cx))
                    .child(Icon::new(IconName::Check).with_size(Size::XSmall)),
            )
        })
        .when(!selectable, |this| {
            this.child(if has_caption {
                let tooltip_text = full_caption.clone();
                div()
                    .absolute()
                    .left(px(1.0))
                    .right(px(1.0))
                    .bottom(px(1.0))
                    .rounded_b(px(11.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .bg(hsla(222.0 / 360.0, 0.42, 0.08, 0.76))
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
                    .child(actions_bar)
                    .into_any_element()
            } else {
                div()
                    .absolute()
                    .right(px(8.0))
                    .bottom(px(8.0))
                    .h(px(32.0))
                    .px(px(4.0))
                    .rounded(px(9.0))
                    .bg(hsla(222.0 / 360.0, 0.42, 0.08, 0.78))
                    .border_1()
                    .border_color(hsla(0.0, 0.0, 1.0, 0.14))
                    .flex()
                    .items_center()
                    .when(!applying, |this| {
                        this.opacity(0.0)
                            .group_hover("wallpaper-card", |s| s.opacity(1.0))
                    })
                    .child(actions_bar)
                    .into_any_element()
            })
        })
}
