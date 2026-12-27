use crate::service::AppService;
use crate::settings::{FieldChanged, Settings};
use crate::source::types::ImageItem;
use crate::ui::components::image_card::{extract_copyright, render_rounded_image, short_card_title};
use crate::ui::pages::format_time_for_input;
use crate::ui::preview_window::PreviewRequest;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{div, hsla, px, Context, FontWeight, Window};
use std::path::PathBuf;

pub struct HomePage {
    service: AppService,
    settings: Settings,
    item: Option<ImageItem>,
    image_path: Option<PathBuf>,
    loading: bool,
    applying: bool,
    error: Option<String>,
}

impl HomePage {
    pub fn new(service: AppService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = service.settings();
        let mut page = Self {
            service,
            settings,
            item: None,
            image_path: None,
            loading: false,
            applying: false,
            error: None,
        };
        page.load_today(window, cx);
        page
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn on_settings_updated(
        &mut self,
        settings: Settings,
        changed: FieldChanged,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings = settings;
        if changed.contains(FieldChanged::CURRENT_SOURCE) {
            self.item = None;
            self.image_path = None;
            self.load_today(window, cx);
        }
        cx.notify();
    }

    pub fn load_today(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        cx.notify();

        let service = self.service.clone();
        let quality_first = self.settings.quality_first;

        cx.spawn_in(window, async move |this, cx| {
            let result = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.fetch_today().await }
                })
                .await;

            match result {
                Ok(Ok(item)) => {
                    let preview_url = item.preview_url(quality_first).to_string();
                    let _ = this.update(cx, |view, cx| {
                        view.item = Some(item);
                        view.image_path = None;
                        view.loading = false;
                        cx.notify();
                    });

                    if !preview_url.is_empty() {
                        let resolved = service
                            .spawn_bg({
                                let service = service.clone();
                                async move { service.resolve_original(&preview_url).await }
                            })
                            .await;
                        if let Ok(Ok(path)) = resolved {
                            let _ = this.update(cx, |view, cx| {
                                view.image_path = Some(path);
                                cx.notify();
                            });
                        }
                    }
                }
                Ok(Err(err)) => {
                    let msg = format!("获取今日图片失败: {err}");
                    let _ = this.update_in(cx, |view, window, cx| {
                        view.loading = false;
                        view.error = Some(msg.clone());
                        window.push_notification(Notification::error(msg), cx);
                        cx.notify();
                    });
                }
                Err(err) => {
                    let msg = format!("任务异常: {err}");
                    let _ = this.update_in(cx, |view, window, cx| {
                        view.loading = false;
                        view.error = Some(msg.clone());
                        window.push_notification(Notification::error(msg), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn apply_wallpaper(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        if url.trim().is_empty() || self.applying {
            return;
        }
        self.applying = true;
        cx.notify();

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.apply_wallpaper_now(url).await }
                })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view.applying = false;
                match res {
                    Ok(Ok(())) => {
                        view.settings = view.service.settings();
                        window.push_notification(Notification::success("壁纸设置成功"), cx);
                    }
                    Ok(Err(err)) => {
                        window.push_notification(
                            Notification::error(format!("设置壁纸失败: {err}")),
                            cx,
                        );
                    }
                    Err(err) => {
                        window.push_notification(
                            Notification::error(format!("任务异常: {err}")),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport_w: f32 = window.viewport_size().width.into();
        let content_w = (viewport_w - 250.0).max(320.0);
        let hero_h = (content_w * 9.0 / 16.0).round();
        let hero_section = if let Some(item) = &self.item {
            let apply_url = item.preferred_url(self.settings.quality_first).to_string();
            let full_caption = item.display_caption();
            let title = short_card_title(&full_caption);
            let copyright = extract_copyright(&full_caption);
            let is_current = !apply_url.is_empty() && self.settings.current_image == apply_url;

            let preview_url = apply_url.clone();
            let preview_cap = full_caption.clone();
            let preview_path = self.image_path.clone();
            let apply_url_btn = apply_url.clone();

            let hero_border = if is_current {
                hsla(211.0 / 360.0, 0.95, 0.52, 0.85)
            } else {
                hsla(220.0 / 360.0, 0.14, 0.86, 0.9)
            };
            let hero_placeholder = div()
                .size_full()
                .rounded(px(14.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                .child(Spinner::new().with_size(Size::Medium))
                .child(div().text_xs().child("加载高清壁纸中..."))
                .into_any_element();

            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .id("today-hero-stage")
                        .cursor_pointer()
                        .relative()
                        .w_full()
                        .h(px(hero_h))
                        .rounded(px(14.0))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            crate::ui::open_preview_window(
                                PreviewRequest {
                                    apply_url: preview_url.clone(),
                                    caption: preview_cap.clone(),
                                    thumb_path: preview_path.clone(),
                                    original_path: preview_path.clone(),
                                },
                                cx,
                            );
                        }))
                        .child(render_rounded_image(
                            self.image_path.as_ref(),
                            14.0,
                            hero_border,
                            hero_placeholder,
                        ))
                        .when(is_current, |this| {
                            this.child(
                                div()
                                    .absolute()
                                    .top(px(12.0))
                                    .left(px(12.0))
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded_full()
                                    .bg(hsla(211.0 / 360.0, 0.95, 0.50, 0.92))
                                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("当前桌面壁纸"),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .px(px(16.0))
                        .py(px(14.0))
                        .rounded(px(12.0))
                        .bg(hsla(220.0 / 360.0, 0.18, 0.97, 1.0))
                        .border_1()
                        .border_color(hsla(220.0 / 360.0, 0.14, 0.90, 1.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.0))
                        .child(
                            div()
                                .id("today-meta-text")
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .when(!full_caption.is_empty(), |this| {
                                    let tip = full_caption.clone();
                                    this.tooltip(move |window, cx| {
                                        Tooltip::new(tip.clone()).build(window, cx)
                                    })
                                })
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(hsla(222.0 / 360.0, 0.35, 0.14, 1.0))
                                        .line_clamp(1)
                                        .text_ellipsis()
                                        .child(if title.is_empty() {
                                            "今日精选壁纸".to_string()
                                        } else {
                                            title
                                        }),
                                )
                                .when_some(copyright, |this, c| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                                            .line_clamp(1)
                                            .text_ellipsis()
                                            .child(c),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .bg(hsla(220.0 / 360.0, 0.14, 0.92, 1.0))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(hsla(220.0 / 360.0, 0.14, 0.38, 1.0))
                                        .child(if self.settings.quality_first {
                                            "UHD / 原图"
                                        } else {
                                            "1080P"
                                        }),
                                )
                                .child(
                                    Button::new("today-apply-primary")
                                        .primary()
                                        .small()
                                        .loading(self.applying)
                                        .icon(Icon::new(IconName::Check))
                                        .label(if is_current { "重新应用" } else { "设为壁纸" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.apply_wallpaper(apply_url_btn.clone(), window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element()
        } else if self.loading {
            div()
                .w_full()
                .h(px(hero_h))
                .rounded(px(14.0))
                .bg(hsla(220.0 / 360.0, 0.16, 0.95, 1.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(Spinner::new().with_size(Size::Large))
                .child(
                    div()
                        .text_sm()
                        .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                        .child("正在获取今日精选壁纸..."),
                )
                .into_any_element()
        } else {
            div()
                .w_full()
                .h(px(hero_h))
                .rounded(px(14.0))
                .bg(hsla(220.0 / 360.0, 0.16, 0.95, 1.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                        .child(
                            self.error
                                .clone()
                                .unwrap_or_else(|| "暂无今日图片".to_string()),
                        ),
                )
                .child(
                    Button::new("retry-today")
                        .primary()
                        .small()
                        .label("重新获取")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.load_today(window, cx);
                        })),
                )
                .into_any_element()
        };

        let status_strip = div()
            .w_full()
            .px(px(16.0))
            .py(px(10.0))
            .rounded(px(10.0))
            .bg(hsla(220.0 / 360.0, 0.16, 0.97, 1.0))
            .border_1()
            .border_color(hsla(220.0 / 360.0, 0.14, 0.91, 1.0))
            .flex()
            .items_center()
            .gap(px(18.0))
            .text_xs()
            .text_color(hsla(220.0 / 360.0, 0.10, 0.45, 1.0))
            .child(format!(
                "自动更新：{}",
                if self.settings.auto_update {
                    let t = format_time_for_input(&self.settings.time_to_update);
                    if t.is_empty() {
                        "已开启".to_string()
                    } else {
                        format!("每日 {t}")
                    }
                } else {
                    "未开启".to_string()
                }
            ))
            .child(format!(
                "开机自启：{}",
                if self.settings.auto_run_at_system_boot {
                    "已开启"
                } else {
                    "未开启"
                }
            ));

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(hero_section)
            .child(status_strip)
    }
}
