use super::PreviewView;
use crate::ui::components::title_bar::render_window_title_bar;
use crate::ui::palette::AppPalette;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, hsla, img, px, relative, Animation, AnimationExt as _, Context, ImageSource, KeyDownEvent,
    ObjectFit, SharedString, Window,
};
use std::time::Duration;

fn cubic_ease_out(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

impl Render for PreviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = AppPalette::from_window(window);
        let apply_url = self
            .current()
            .map(|r| r.apply_url.clone())
            .unwrap_or_default();
        let caption = self
            .current()
            .map(|r| r.caption.clone())
            .unwrap_or_default();
        let is_current = !apply_url.is_empty() && self.service.settings().current_image == apply_url;
        let has_multiple = self.items.len() > 1;
        let counter_label = format!("{} / {}", self.index + 1, self.items.len());

        let (stage_bg, veil_bg, spinner_badge_bg, nav_btn_bg, nav_btn_hover, nav_btn_fg) =
            if palette.is_dark {
                (
                    hsla(222.0 / 360.0, 0.20, 0.09, 1.0),
                    hsla(222.0 / 360.0, 0.24, 0.10, 0.16),
                    hsla(222.0 / 360.0, 0.25, 0.14, 0.72),
                    hsla(222.0 / 360.0, 0.30, 0.10, 0.68),
                    hsla(222.0 / 360.0, 0.30, 0.18, 0.90),
                    hsla(0.0, 0.0, 1.0, 0.90),
                )
            } else {
                (
                    hsla(220.0 / 360.0, 0.16, 0.95, 1.0),
                    hsla(220.0 / 360.0, 0.20, 0.98, 0.20),
                    hsla(0.0, 0.0, 1.0, 0.80),
                    hsla(0.0, 0.0, 1.0, 0.78),
                    hsla(0.0, 0.0, 1.0, 0.96),
                    hsla(222.0 / 360.0, 0.35, 0.16, 0.90),
                )
            };

        let load_gen = self.load_gen;
        let show_loading =
            self.loading_full || (self.full_image.is_none() && self.thumb_path.is_none());

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(stage_bg)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => window.remove_window(),
                    "left" => this.prev(cx),
                    "right" => this.next(cx),
                    _ => {}
                }
            }))
            .when(!cfg!(target_os = "macos"), |this| {
                this.child(render_window_title_bar("壁纸预览", palette))
            })
            // Native image stage
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .pt(if cfg!(target_os = "macos") {
                        px(34.0)
                    } else {
                        px(14.0)
                    })
                    .px(px(16.0))
                    .pb(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .rounded(px(10.0))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            // Layer 1: Soft thumbnail base layer (instant preview)
                            .when_some(self.thumb_path.clone(), |this, thumb| {
                                this.child(
                                    img(thumb)
                                        .absolute()
                                        .inset_0()
                                        .size_full()
                                        .rounded(px(10.0))
                                        .object_fit(ObjectFit::Contain),
                                )
                            })
                            // Layer 2: Pre-decoded HD RenderImage smoothly cross-fading in
                            .when_some(self.full_image.clone(), |this, full_img| {
                                let anim_id = SharedString::from(format!("hd-fade-{load_gen}"));
                                this.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .size_full()
                                        .child(
                                            img(ImageSource::Render(full_img))
                                                .size_full()
                                                .rounded(px(10.0))
                                                .object_fit(ObjectFit::Contain),
                                        )
                                        .with_animation(
                                            anim_id,
                                            Animation::new(Duration::from_millis(260))
                                                .with_easing(cubic_ease_out),
                                            |el, delta| el.opacity(delta),
                                        ),
                                )
                            })
                            // Layer 3: Gentle, animated frost veil + subtle Spinner while HD loads
                            .when(show_loading, |this| {
                                let veil_anim_id =
                                    SharedString::from(format!("veil-fade-{load_gen}"));
                                this.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded(px(10.0))
                                        .bg(veil_bg)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            div()
                                                .w(px(36.0))
                                                .h(px(36.0))
                                                .rounded_full()
                                                .bg(spinner_badge_bg)
                                                .border_1()
                                                .border_color(palette.card_border)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_color(palette.text_primary)
                                                .child(Spinner::new().with_size(Size::Small)),
                                        )
                                        .with_animation(
                                            veil_anim_id,
                                            Animation::new(Duration::from_millis(180))
                                                .with_easing(cubic_ease_out),
                                            |el, delta| el.opacity(delta),
                                        ),
                                )
                            }),
                    )
                    // Keep prev/next arrows above the stage so rapid browsing never blocks
                    .when(has_multiple, |this| {
                        this.child(
                            div()
                                .id("preview-nav-prev")
                                .cursor_pointer()
                                .absolute()
                                .left(px(26.0))
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded_full()
                                .bg(nav_btn_bg)
                                .border_1()
                                .border_color(palette.card_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(nav_btn_fg)
                                .hover(move |s| s.bg(nav_btn_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prev(cx);
                                }))
                                .child(Icon::new(IconName::ChevronLeft).with_size(Size::Medium)),
                        )
                        .child(
                            div()
                                .id("preview-nav-next")
                                .cursor_pointer()
                                .absolute()
                                .right(px(26.0))
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded_full()
                                .bg(nav_btn_bg)
                                .border_1()
                                .border_color(palette.card_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(nav_btn_fg)
                                .hover(move |s| s.bg(nav_btn_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.next(cx);
                                }))
                                .child(Icon::new(IconName::ChevronRight).with_size(Size::Medium)),
                        )
                    }),
            )
            // Native bottom toolbar
            .child(
                div()
                    .w_full()
                    .px(px(18.0))
                    .py(px(12.0))
                    .bg(palette.toolbar_bg)
                    .border_t_1()
                    .border_color(palette.hairline)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .line_height(relative(1.45))
                            .text_color(palette.text_secondary)
                            .child(caption),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .when(has_multiple, |this| {
                                this.child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded_full()
                                        .bg(palette.badge_bg)
                                        .text_xs()
                                        .text_color(palette.text_muted)
                                        .child(counter_label),
                                )
                            })
                            .child(
                                Button::new("preview-window-apply")
                                    .primary()
                                    .small()
                                    .loading(self.applying)
                                    .icon(Icon::new(IconName::Check))
                                    .label(if is_current { "重新应用" } else { "设为壁纸" })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.apply_wallpaper(window, cx);
                                    })),
                            ),
                    ),
            )
    }
}
