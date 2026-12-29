mod sidebar;
mod toolbar;

use crate::service::AppService;
use crate::settings::{Settings, SettingsPatch};
use crate::ui::components::title_bar::render_main_title_bar;
use crate::ui::pages::gallery::GalleryPage;
use crate::ui::pages::home::HomePage;
use crate::ui::pages::local::LocalPage;
use crate::ui::pages::Page;
use crate::ui::palette::AppPalette;
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Theme, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context, Entity, Subscription, Window};

pub struct MainView {
    service: AppService,
    pub(super) page: Page,
    pub(super) settings: Settings,

    pub(super) home_page: Entity<HomePage>,
    pub(super) gallery_page: Entity<GalleryPage>,
    pub(super) local_page: Entity<LocalPage>,
    menu_bar: Option<Entity<AppMenuBar>>,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(service: AppService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        let appearance_sub = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
            cx.notify();
        });

        let settings = service.settings();
        let home_page = cx.new(|cx| HomePage::new(service.clone(), window, cx));
        let gallery_page = cx.new(|_| GalleryPage::new(service.clone()));
        let local_page = cx.new(|_| LocalPage::new(service.clone()));
        let home_sub = cx.observe(&home_page, |_, _, cx| cx.notify());
        let gallery_sub = cx.observe(&gallery_page, |_, _, cx| cx.notify());
        let local_sub = cx.observe(&local_page, |_, _, cx| cx.notify());

        let menu_bar = if cfg!(target_os = "macos") {
            None
        } else {
            Some(AppMenuBar::new(cx))
        };

        let mut view = Self {
            service,
            page: Page::Home,
            settings,
            home_page,
            gallery_page,
            local_page,
            menu_bar,
            _subs: vec![appearance_sub, home_sub, gallery_sub, local_sub],
        };

        view.start_settings_sync(window, cx);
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

    pub(super) fn switch_source_quick(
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

    pub(super) fn switch_page(&mut self, next: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Local && next != Page::Local {
            self.local_page.update(cx, |p, cx| p.exit_select_mode(cx));
        }
        self.page = next;
        match next {
            Page::Home => {}
            Page::More => {
                self.gallery_page
                    .update(cx, |p, cx| p.ensure_loaded(window, cx));
            }
            Page::Local => {
                self.local_page
                    .update(cx, |p, cx| p.ensure_loaded(window, cx));
            }
        }
        cx.notify();
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = AppPalette::from_window(window);
        let content = match self.page {
            Page::Home => self.home_page.clone().into_any_element(),
            Page::More => self.gallery_page.clone().into_any_element(),
            Page::Local => self.local_page.clone().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when_some(self.menu_bar.clone(), |this, menu_bar| {
                this.child(render_main_title_bar(menu_bar, palette))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .overflow_hidden()
                    .child(self.render_sidebar(palette, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .bg(palette.content_bg)
                            .child(self.render_toolbar(palette, cx))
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
                    ),
            )
    }
}
