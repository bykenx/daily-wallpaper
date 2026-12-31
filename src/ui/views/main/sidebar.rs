use super::MainView;
use crate::ui::pages::Page;

fn format_time_for_input(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 5 {
        trimmed[..5].to_string()
    } else {
        trimmed.to_string()
    }
}
use crate::ui::palette::AppPalette;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{div, hsla, px, Context, FontWeight, SharedString};

impl MainView {
    pub(super) fn render_sidebar(
        &self,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let auto_status = if self.settings.auto_update {
            let t = format_time_for_input(&self.settings.time_to_update);
            if t.is_empty() {
                "自动更新".to_string()
            } else {
                format!("{t} 更新")
            }
        } else {
            "手动模式".to_string()
        };

        div()
            .w(px(210.0))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_between()
            .bg(palette.sidebar_bg)
            .border_r_1()
            .border_color(palette.sidebar_border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt(if cfg!(target_os = "macos") {
                        px(46.0)
                    } else {
                        px(12.0)
                    })
                    .px(px(12.0))
                    .gap(px(3.0))
                    .child(self.render_nav_item(Page::Home, "今日精选", IconName::Sun, palette, cx))
                    .child(self.render_nav_item(
                        Page::More,
                        "在线图库",
                        IconName::LayoutDashboard,
                        palette,
                        cx,
                    ))
                    .child(self.render_nav_item(
                        Page::Local,
                        "本地收藏",
                        IconName::Folder,
                        palette,
                        cx,
                    )),
            )
            .child(
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(palette.sidebar_border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(if self.settings.auto_update {
                                        hsla(142.0 / 360.0, 0.72, 0.45, 1.0)
                                    } else {
                                        palette.text_muted
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(palette.text_muted)
                                    .child(auto_status),
                            ),
                    )
                    .child(
                        div()
                            .id("sidebar-settings-gear")
                            .cursor_pointer()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(palette.text_muted)
                            .hover(move |s| {
                                s.bg(palette.hover_bg).text_color(palette.text_primary)
                            })
                            .tooltip(|window, cx| {
                                let tip = if cfg!(target_os = "macos") {
                                    "偏好设置 (⌘,)"
                                } else {
                                    "偏好设置 (Ctrl+,)"
                                };
                                Tooltip::new(tip).build(window, cx)
                            })
                            .on_click(|_, _, cx| {
                                crate::ui::open_settings_window(cx);
                            })
                            .child(Icon::new(IconName::Settings).with_size(Size::Small)),
                    ),
            )
    }

    fn render_nav_item(
        &self,
        page: Page,
        label: &'static str,
        icon: IconName,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.page == page;
        let id = SharedString::from(format!("nav-{page:?}"));

        div()
            .id(id)
            .cursor_pointer()
            .h(px(34.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .gap(px(9.0))
            .bg(if active {
                palette.accent_bg
            } else {
                hsla(0.0, 0.0, 0.0, 0.0)
            })
            .hover(move |s| {
                s.bg(if active {
                    palette.accent_bg_hover
                } else {
                    palette.hover_bg
                })
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.switch_page(page, window, cx);
            }))
            .child(
                Icon::new(icon)
                    .with_size(Size::Small)
                    .text_color(if active {
                        palette.accent_text
                    } else {
                        palette.text_muted
                    }),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active {
                        palette.accent_text
                    } else {
                        palette.text_secondary
                    })
                    .child(label),
            )
    }
}
