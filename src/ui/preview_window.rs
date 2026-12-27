use crate::service::AppService;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, hsla, img, px, relative, Context, KeyDownEvent, ObjectFit, Window,
};
use std::path::PathBuf;

#[derive(Clone)]
pub struct PreviewRequest {
    pub apply_url: String,
    pub caption: String,
    pub thumb_path: Option<PathBuf>,
    pub original_path: Option<PathBuf>,
}

pub struct PreviewView {
    service: AppService,
    apply_url: String,
    caption: String,
    image_path: Option<PathBuf>,
    loading_full: bool,
    applying: bool,
}

impl PreviewView {
    pub fn new(service: AppService, req: PreviewRequest, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            service,
            apply_url: String::new(),
            caption: String::new(),
            image_path: None,
            loading_full: false,
            applying: false,
        };
        view.set_request(req, cx);
        view
    }

    pub fn set_request(&mut self, req: PreviewRequest, cx: &mut Context<Self>) {
        self.apply_url = req.apply_url.clone();
        self.caption = req.caption;
        self.applying = false;

        if let Some(orig) = req.original_path {
            self.image_path = Some(orig);
            self.loading_full = false;
            cx.notify();
            return;
        }

        self.image_path = req.thumb_path;
        self.loading_full = !req.apply_url.trim().is_empty();
        cx.notify();

        if req.apply_url.trim().is_empty() {
            return;
        }

        let target_url = req.apply_url;
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let url_bg = target_url.clone();
            let svc_bg = service.clone();
            let res = service
                .spawn_bg(async move { svc_bg.resolve_original(&url_bg).await })
                .await;

            let _ = this.update(cx, |view, cx| {
                if view.apply_url == target_url {
                    view.loading_full = false;
                    if let Ok(Ok(path)) = res {
                        view.image_path = Some(path);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn apply_wallpaper(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.apply_url.clone();
        if url.trim().is_empty() || self.applying {
            return;
        }
        self.applying = true;
        cx.notify();

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let url_bg = url.clone();
            let svc_bg = service.clone();
            let res = service
                .spawn_bg(async move { svc_bg.apply_wallpaper_now(url_bg).await })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view.applying = false;
                match res {
                    Ok(Ok(())) => {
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

impl Render for PreviewView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_current = !self.apply_url.is_empty()
            && self.service.settings().current_image == self.apply_url;
        let has_caption = !self.caption.trim().is_empty();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(hsla(222.0 / 360.0, 0.22, 0.09, 1.0))
            .on_key_down(|event: &KeyDownEvent, window, _| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            // Native image stage (top padding clears macOS transparent titlebar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .pt(px(34.0))
                    .px(px(16.0))
                    .pb(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if let Some(path) = &self.image_path {
                        img(path.clone())
                            .size_full()
                            .rounded(px(10.0))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element()
                    } else {
                        Spinner::new().with_size(Size::Large).into_any_element()
                    })
                    .when(self.loading_full, |this| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(42.0))
                                .right(px(24.0))
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded_full()
                                .bg(hsla(222.0 / 360.0, 0.45, 0.08, 0.80))
                                .text_color(hsla(0.0, 0.0, 1.0, 0.92))
                                .text_xs()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(Spinner::new().with_size(Size::XSmall))
                                .child("加载高清原图中..."),
                        )
                    }),
            )
            // Native bottom toolbar with full wrapped caption & apply action
            .child(
                div()
                    .w_full()
                    .px(px(18.0))
                    .py(px(12.0))
                    .bg(hsla(222.0 / 360.0, 0.25, 0.12, 0.96))
                    .border_t_1()
                    .border_color(hsla(0.0, 0.0, 1.0, 0.08))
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
                            .text_color(hsla(0.0, 0.0, 1.0, 0.86))
                            .child(if has_caption {
                                self.caption.clone()
                            } else {
                                "按 Esc 或关闭窗口退出预览".to_string()
                            }),
                    )
                    .child(
                        Button::new("preview-window-apply")
                            .primary()
                            .loading(self.applying)
                            .icon(Icon::new(IconName::Check))
                            .label(if is_current { "重新应用" } else { "设为壁纸" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.apply_wallpaper(window, cx);
                            })),
                    ),
            )
    }
}
