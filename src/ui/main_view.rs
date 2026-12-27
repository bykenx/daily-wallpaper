use crate::service::AppService;
use crate::settings::{FieldChanged, Settings, SettingsPatch};
use crate::source;
use crate::ui::components::image_card::render_rounded_image;
use crate::ui::pages::gallery::GalleryPage;
use crate::ui::pages::home::HomePage;
use crate::ui::pages::local::LocalPage;
use crate::ui::pages::{format_time_for_input, source_display_name, Page};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, Size, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{div, hsla, px, Context, Entity, FontWeight, SharedString, Window};
use std::path::PathBuf;

pub struct MainView {
    service: AppService,
    page: Page,
    settings: Settings,
    current_thumb: Option<PathBuf>,

    home_page: Entity<HomePage>,
    gallery_page: Entity<GalleryPage>,
    local_page: Entity<LocalPage>,
}

impl MainView {
    pub fn new(service: AppService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = service.settings();

        let home_page = cx.new(|cx| HomePage::new(service.clone(), window, cx));
        let gallery_page = cx.new(|_| GalleryPage::new(service.clone()));
        let local_page = cx.new(|_| LocalPage::new(service.clone()));

        let mut view = Self {
            service,
            page: Page::Home,
            settings,
            current_thumb: None,
            home_page,
            gallery_page,
            local_page,
        };

        view.start_settings_sync(window, cx);
        view.refresh_current_thumb(cx);
        view
    }

    fn start_settings_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut rx = self.service.subscribe_settings();
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let recv_handle = service.spawn_bg(async move {
                    let event = rx.recv().await;
                    (rx, event)
                });
                let Ok((next_rx, event)) = recv_handle.await else {
                    break;
                };
                rx = next_rx;

                let Ok(event) = event else {
                    break;
                };

                let updated = event.settings;
                let changed = event.changed;
                let res = this.update_in(cx, |view, window, cx| {
                    view.settings = updated.clone();

                    if changed.contains(FieldChanged::CURRENT_IMAGE) {
                        view.refresh_current_thumb(cx);
                    }

                    view.home_page.update(cx, |p, cx| {
                        p.on_settings_updated(updated.clone(), changed, window, cx);
                    });
                    let is_gallery_active = view.page == Page::More;
                    view.gallery_page.update(cx, |p, cx| {
                        p.on_settings_updated(
                            updated.clone(),
                            changed,
                            is_gallery_active,
                            window,
                            cx,
                        );
                    });
                    view.local_page.update(cx, |p, cx| {
                        p.on_settings_updated(updated.clone(), cx);
                    });

                    cx.notify();
                });
                if res.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn refresh_current_thumb(&mut self, cx: &mut Context<Self>) {
        let url = self.settings.current_image.clone();
        if url.is_empty() {
            self.current_thumb = None;
            return;
        }
        let service = self.service.clone();
        cx.spawn(async move |this, cx| {
            let svc_bg = service.clone();
            let thumb = service
                .spawn_bg(async move { svc_bg.resolve_thumbnail(&url).await })
                .await;
            if let Ok(Ok(path)) = thumb {
                let _ = this.update(cx, |view, cx| {
                    view.current_thumb = Some(path);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn switch_source_quick(
        &mut self,
        source_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.effective_source() == source_name {
            return;
        }
        match self.service.update_settings(SettingsPatch {
            current_source: Some(source_name),
            ..Default::default()
        }) {
            Ok((updated, _)) => {
                self.settings = updated;
                cx.notify();
            }
            Err(err) => {
                window.push_notification(Notification::error(format!("切换图源失败: {err}")), cx);
            }
        }
    }

    pub fn refresh_active_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            Page::Home => {
                self.home_page.update(cx, |p, cx| p.load_today(window, cx));
            }
            Page::More => {
                self.gallery_page.update(cx, |p, cx| p.reload(window, cx));
            }
            Page::Local => {
                self.local_page.update(cx, |p, cx| p.reload(window, cx));
            }
        }
    }

    fn switch_page(&mut self, next: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = next;
        match next {
            Page::Home => {}
            Page::More => {
                self.gallery_page.update(cx, |p, cx| p.ensure_loaded(window, cx));
            }
            Page::Local => {
                self.local_page.update(cx, |p, cx| p.ensure_loaded(window, cx));
            }
        }
        cx.notify();
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let auto_status = if self.settings.auto_update {
            let t = format_time_for_input(&self.settings.time_to_update);
            if t.is_empty() {
                "每日自动更新".to_string()
            } else {
                format!("每日 {t} 更新")
            }
        } else {
            "手动切换模式".to_string()
        };

        div()
            .w(px(210.0))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_between()
            .bg(hsla(220.0 / 360.0, 0.16, 0.96, 0.78))
            .border_r_1()
            .border_color(hsla(220.0 / 360.0, 0.14, 0.87, 0.9))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt(px(46.0))
                    .px(px(12.0))
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .pb(px(4.0))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(hsla(220.0 / 360.0, 0.10, 0.52, 1.0))
                                    .child("壁纸"),
                            )
                            .child(self.render_nav_item(Page::Home, "今日精选", IconName::Sun, cx))
                            .child(self.render_nav_item(
                                Page::More,
                                "在线图库",
                                IconName::LayoutDashboard,
                                cx,
                            ))
                            .child(self.render_nav_item(
                                Page::Local,
                                "本地收藏",
                                IconName::Folder,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .p(px(12.0))
                    .border_t_1()
                    .border_color(hsla(220.0 / 360.0, 0.14, 0.88, 0.8))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        // Sidebar inner width is 210 - 24 = 186px -> 16:9 height = 105px
                        div().w_full().h(px(105.0)).child(render_rounded_image(
                            self.current_thumb.as_ref(),
                            9.0,
                            hsla(220.0 / 360.0, 0.14, 0.82, 0.9),
                            div()
                                .size_full()
                                .rounded(px(9.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .text_color(hsla(220.0 / 360.0, 0.10, 0.52, 1.0))
                                .child("暂无当前壁纸")
                                .into_any_element(),
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .px(px(2.0))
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
                                                hsla(142.0 / 360.0, 0.72, 0.42, 1.0)
                                            } else {
                                                hsla(220.0 / 360.0, 0.10, 0.65, 1.0)
                                            }),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(hsla(220.0 / 360.0, 0.10, 0.44, 1.0))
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
                                    .text_color(hsla(220.0 / 360.0, 0.12, 0.44, 1.0))
                                    .hover(|s| {
                                        s.bg(hsla(220.0 / 360.0, 0.15, 0.0, 0.06))
                                            .text_color(hsla(222.0 / 360.0, 0.35, 0.16, 1.0))
                                    })
                                    .tooltip(|window, cx| {
                                        Tooltip::new("偏好设置 (⌘,)").build(window, cx)
                                    })
                                    .on_click(|_, _, cx| {
                                        crate::ui::open_settings_window(cx);
                                    })
                                    .child(Icon::new(IconName::Settings).with_size(Size::Small)),
                            ),
                    ),
            )
    }

    fn render_nav_item(
        &self,
        page: Page,
        label: &'static str,
        icon: IconName,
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
                hsla(211.0 / 360.0, 0.95, 0.52, 0.13)
            } else {
                hsla(0.0, 0.0, 0.0, 0.0)
            })
            .hover(|s| {
                s.bg(if active {
                    hsla(211.0 / 360.0, 0.95, 0.52, 0.16)
                } else {
                    hsla(220.0 / 360.0, 0.15, 0.0, 0.05)
                })
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.switch_page(page, window, cx);
            }))
            .child(
                Icon::new(icon)
                    .with_size(Size::Small)
                    .text_color(if active {
                        hsla(211.0 / 360.0, 0.92, 0.44, 1.0)
                    } else {
                        hsla(220.0 / 360.0, 0.12, 0.44, 1.0)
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
                        hsla(211.0 / 360.0, 0.92, 0.40, 1.0)
                    } else {
                        hsla(220.0 / 360.0, 0.18, 0.22, 1.0)
                    })
                    .child(label),
            )
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let local_count = self.local_page.read(cx).loaded_count();
        let (title, badge) = match self.page {
            Page::Home => (
                "今日精选",
                Some(source_display_name(self.settings.effective_source())),
            ),
            Page::More => (
                "在线图库",
                Some(source_display_name(self.settings.effective_source())),
            ),
            Page::Local => (
                "本地收藏",
                if local_count == 0 {
                    None
                } else {
                    Some(format!("已加载 {local_count} 张"))
                },
            ),
        };

        let show_source_switcher = matches!(self.page, Page::Home | Page::More);
        let active_source = self.settings.effective_source().to_string();
        let home_loading = self.home_page.read(cx).is_loading();
        let gallery_loading = self.gallery_page.read(cx).is_loading();
        let local_loading = self.local_page.read(cx).is_loading();

        div()
            .w_full()
            .h(px(52.0))
            .flex_shrink_0()
            .px(px(20.0))
            .bg(hsla(0.0, 0.0, 1.0, 0.92))
            .border_b_1()
            .border_color(hsla(220.0 / 360.0, 0.14, 0.90, 0.95))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(hsla(222.0 / 360.0, 0.35, 0.14, 1.0))
                            .child(title),
                    )
                    .when_some(badge, |this, text| {
                        this.child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(hsla(220.0 / 360.0, 0.16, 0.94, 1.0))
                                .text_xs()
                                .text_color(hsla(220.0 / 360.0, 0.12, 0.44, 1.0))
                                .child(text),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .when(show_source_switcher, |this| {
                        this.child(self.render_source_segmented(&active_source, cx))
                    })
                    .when(self.page == Page::Home, |this| {
                        this.child(
                            Button::new("toolbar-refresh-home")
                                .ghost()
                                .small()
                                .loading(home_loading)
                                .label("刷新")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.home_page.update(cx, |p, cx| p.load_today(window, cx));
                                })),
                        )
                    })
                    .when(self.page == Page::More, |this| {
                        this.child(
                            Button::new("toolbar-refresh-more")
                                .ghost()
                                .small()
                                .loading(gallery_loading)
                                .label("刷新")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.gallery_page.update(cx, |p, cx| p.reload(window, cx));
                                })),
                        )
                    })
                    .when(self.page == Page::Local, |this| {
                        this.child(
                            Button::new("toolbar-refresh-local")
                                .ghost()
                                .small()
                                .loading(local_loading)
                                .label("刷新")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.local_page.update(cx, |p, cx| p.reload(window, cx));
                                })),
                        )
                    }),
            )
    }

    fn render_source_segmented(
        &self,
        active_source: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sources = source::descriptions();
        div()
            .p(px(2.0))
            .rounded(px(8.0))
            .bg(hsla(220.0 / 360.0, 0.16, 0.93, 1.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .children(sources.into_iter().map(|src| {
                let selected = active_source == src.name;
                let name = src.name.to_string();
                let id = SharedString::from(format!("seg-src-{}", src.name));
                div()
                    .id(id)
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .text_xs()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .bg(if selected {
                        hsla(0.0, 0.0, 1.0, 1.0)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.0)
                    })
                    .text_color(if selected {
                        hsla(222.0 / 360.0, 0.35, 0.14, 1.0)
                    } else {
                        hsla(220.0 / 360.0, 0.12, 0.44, 1.0)
                    })
                    .when(selected, |s| s.shadow_xs())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.switch_source_quick(name.clone(), window, cx);
                    }))
                    .child(if src.name == "bing" {
                        "Bing"
                    } else {
                        src.description
                    })
            }))
    }
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.page {
            Page::Home => self.home_page.clone().into_any_element(),
            Page::More => self.gallery_page.clone().into_any_element(),
            Page::Local => self.local_page.clone().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .overflow_hidden()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(hsla(0.0, 0.0, 0.99, 0.97))
                    .child(self.render_toolbar(cx))
                    .child(
                        div()
                            .id("main-scroll-area")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_y_scroll()
                            .p(px(20.0))
                            .pb(px(28.0))
                            .child(content),
                    ),
            )
    }
}
