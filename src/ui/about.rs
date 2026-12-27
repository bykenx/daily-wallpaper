use crate::ui::palette::AppPalette;
use gpui_kit::component::Theme;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, img, px, Context, FontWeight, Image, ImageFormat, KeyDownEvent, ObjectFit, Subscription,
    Window,
};
use std::sync::Arc;

pub const APP_VERSION: &str = include_str!("../../version.txt");
const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/AppIcon.png");

pub fn version_str() -> &'static str {
    APP_VERSION.trim()
}

pub struct AboutView {
    icon_image: Arc<Image>,
    was_active: bool,
    _subs: Vec<Subscription>,
}

impl AboutView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        let initial_active = window.is_window_active();
        let act_sub = cx.observe_window_activation(window, |this, window, _| {
            if window.is_window_active() {
                this.was_active = true;
            } else if this.was_active {
                window.remove_window();
            }
        });
        let app_sub = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
            cx.notify();
        });
        Self {
            icon_image: Arc::new(Image::from_bytes(ImageFormat::Png, APP_ICON_PNG.to_vec())),
            was_active: initial_active,
            _subs: vec![act_sub, app_sub],
        }
    }
}

impl Render for AboutView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let palette = AppPalette::from_window(window);

        div()
            .size_full()
            .pt(px(32.0))
            .pb(px(22.0))
            .px(px(24.0))
            .bg(palette.about_bg)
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
                    .w(px(72.0))
                    .h(px(72.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(self.icon_image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .text_color(palette.text_primary)
                    .child("Daily Wallpaper"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(palette.text_muted)
                    .child(format!("版本 {}", version_str())),
            )
            .child(
                div()
                    .pt(px(2.0))
                    .text_xs()
                    .text_color(palette.text_muted)
                    .child("每天自动切换桌面壁纸"),
            )
    }
}
