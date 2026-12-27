use gpui_kit::component::{Icon, IconName, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{div, hsla, px, Context, FontWeight, KeyDownEvent, Subscription, Window};

pub const APP_VERSION: &str = include_str!("../../version.txt");

pub fn version_str() -> &'static str {
    APP_VERSION.trim()
}

pub struct AboutView {
    was_active: bool,
    _activation_sub: Subscription,
}

impl AboutView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_active = window.is_window_active();
        let sub = cx.observe_window_activation(window, |this, window, _| {
            if window.is_window_active() {
                this.was_active = true;
            } else if this.was_active {
                window.remove_window();
            }
        });
        Self {
            was_active: initial_active,
            _activation_sub: sub,
        }
    }
}

impl Render for AboutView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .pt(px(32.0))
            .pb(px(22.0))
            .px(px(24.0))
            .bg(hsla(0.0, 0.0, 0.98, 0.96))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .on_key_down(|event: &KeyDownEvent, window, _| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .child(
                div()
                    .w(px(56.0))
                    .h(px(56.0))
                    .rounded(px(14.0))
                    .bg(hsla(211.0 / 360.0, 0.92, 0.52, 1.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                    .child(Icon::new(IconName::Sun).with_size(Size::Large)),
            )
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .text_color(hsla(222.0 / 360.0, 0.35, 0.14, 1.0))
                    .child("Daily Wallpaper"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(hsla(220.0 / 360.0, 0.10, 0.46, 1.0))
                    .child(format!("版本 {}", version_str())),
            )
            .child(
                div()
                    .pt(px(2.0))
                    .text_xs()
                    .text_color(hsla(220.0 / 360.0, 0.10, 0.52, 1.0))
                    .child("每天自动切换桌面壁纸"),
            )
    }
}
