mod layout;
mod sections;

use crate::service::auto_updater::normalize_update_time;
use crate::service::{AppService, CacheStats};
use crate::settings::Settings;
use crate::source::types::WallpaperSource;
use crate::ui::components::title_bar::render_window_title_bar;
use crate::ui::palette::AppPalette;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::select::{SelectEvent, SelectItem, SelectState};
use gpui_kit::component::time_field::{
    HourCycle, TimeFieldEvent, TimeFieldState, TimePrecision,
};
use gpui_kit::component::{IndexPath, Theme, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, Context, Entity, KeyDownEvent, PromptButton, PromptLevel, SharedString, Subscription,
    Window,
};
use jiff::civil::Time as CivilTime;

#[derive(Clone)]
pub(super) struct SourceOption {
    source: WallpaperSource,
    label: SharedString,
}

impl SelectItem for SourceOption {
    type Value = WallpaperSource;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.source
    }
}

pub struct SettingsView {
    service: AppService,
    pub(super) settings: Settings,
    pub(super) source_select: Entity<SelectState<Vec<SourceOption>>>,
    pub(super) current_image_input: Entity<InputState>,
    pub(super) time_field: Entity<TimeFieldState>,
    pub(super) cache_stats: Option<CacheStats>,
    pub(super) cleaning_cache: bool,
    _subs: Vec<Subscription>,
}

fn parse_civil_time(raw: &str) -> CivilTime {
    let (h, m) = normalize_update_time(raw).unwrap_or((9, 0));
    jiff::civil::time(h as i8, m as i8, 0, 0)
}

impl SettingsView {
    pub fn new(service: AppService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        let settings = service.settings();
        let initial_image = settings.current_image.clone();
        let initial_time = parse_civil_time(&settings.time_to_update);
        let active_source = settings.current_source;

        let source_options: Vec<SourceOption> = WallpaperSource::ALL
            .iter()
            .copied()
            .map(|src| SourceOption {
                source: src,
                label: SharedString::from(src.label()),
            })
            .collect();
        let initial_source_idx = source_options
            .iter()
            .position(|o| o.source == active_source)
            .map(IndexPath::new);

        let source_select =
            cx.new(|cx| SelectState::new(source_options, initial_source_idx, window, cx));

        let current_image_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("图片链接或本地路径");
            if !initial_image.is_empty() {
                state.set_value(initial_image, window, cx);
            }
            state
        });

        let time_field = cx.new(|cx| {
            let mut state = TimeFieldState::new(window, cx)
                .hour_cycle(HourCycle::H23)
                .precision(TimePrecision::Minute);
            state.set_time(initial_time, window, cx);
            state
        });

        let source_sub = cx.subscribe_in(
            &source_select,
            window,
            |this, _, event: &SelectEvent<Vec<SourceOption>>, window, cx| {
                if let SelectEvent::Confirm(Some(src)) = event {
                    if this.settings.current_source != *src {
                        let next_src = *src;
                        this.update_settings(
                            move |s| {
                                s.current_source = next_src;
                            },
                            window,
                            cx,
                        );
                    }
                }
            },
        );

        let img_sub = cx.subscribe_in(
            &current_image_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.commit_current_image(window, cx);
                }
            },
        );

        let time_sub = cx.subscribe_in(
            &time_field,
            window,
            |this, _, event: &TimeFieldEvent, window, cx| {
                let TimeFieldEvent::Change(t) = event;
                if !this.settings.auto_update {
                    return;
                }
                let normalized = format!("{:02}:{:02}:00", t.hour(), t.minute());
                if normalized == this.settings.time_to_update {
                    return;
                }
                this.update_settings(
                    move |s| {
                        s.time_to_update = normalized;
                    },
                    window,
                    cx,
                );
            },
        );

        let appearance_sub = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
            cx.notify();
        });

        let mut page = Self {
            service,
            settings,
            source_select,
            current_image_input,
            time_field,
            cache_stats: None,
            cleaning_cache: false,
            _subs: vec![source_sub, img_sub, time_sub, appearance_sub],
        };
        page.start_settings_sync(window, cx);
        page.refresh_cache_stats(window, cx);
        page
    }

    fn refresh_cache_stats(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.cache_stats().await }
                })
                .await;
            if let Ok(Ok(stats)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.cache_stats = Some(stats);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn confirm_prune_cache(
        &mut self,
        keep_latest: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cleaning_cache {
            return;
        }
        let (title, detail, ok_label) = if keep_latest == 0 {
            (
                "清空所有本地壁纸缓存？",
                "当前正在使用的桌面壁纸会保留，其余缓存文件将被移除。",
                "清空",
            )
        } else {
            (
                "仅保留最近 30 张本地壁纸？",
                "更早的缓存文件将被移除，当前正在使用的桌面壁纸会保留。",
                "清理",
            )
        };

        let prompt = window.prompt(
            PromptLevel::Warning,
            title,
            Some(detail),
            &[PromptButton::ok(ok_label), PromptButton::cancel("取消")],
            cx,
        );

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            if prompt.await != Ok(0) {
                return;
            }
            let _ = this.update(cx, |view, cx| {
                view.cleaning_cache = true;
                cx.notify();
            });

            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.prune_cache(keep_latest).await }
                })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view.cleaning_cache = false;
                match res {
                    Ok(Ok(removed)) => {
                        let msg = if removed > 0 {
                            format!("已清理 {removed} 张本地缓存")
                        } else {
                            "没有可清理的旧缓存".to_string()
                        };
                        window.push_notification(Notification::success(msg), cx);
                        view.refresh_cache_stats(window, cx);
                    }
                    Ok(Err(err)) => {
                        window.push_notification(
                            Notification::error(format!("清理缓存失败: {err}")),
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

    fn start_settings_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut rx = self.service.subscribe_settings();
        cx.spawn_in(window, async move |this, cx| {
            while rx.changed().await.is_ok() {
                let updated = rx.borrow_and_update().clone();
                let res = this.update_in(cx, |view, window, cx| {
                    view.sync_from_settings(&updated, window, cx);
                });
                if res.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn sync_from_settings(
        &mut self,
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings = settings.clone();
        let img_val = settings.current_image.clone();
        let time_val = parse_civil_time(&settings.time_to_update);
        let active_source = settings.current_source;
        if self.source_select.read(cx).selected_value() != Some(&active_source) {
            self.source_select.update(cx, |state, cx| {
                state.set_selected_value(&active_source, window, cx);
            });
        }
        if self.current_image_input.read(cx).value().as_str() != img_val {
            self.current_image_input
                .update(cx, |state, cx| state.set_value(img_val, window, cx));
        }
        if self.time_field.read(cx).time() != time_val {
            self.time_field
                .update(cx, |state, cx| state.set_time(time_val, window, cx));
        }
        cx.notify();
    }

    pub(super) fn update_settings(
        &mut self,
        mutate: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.update_settings(mutate) {
            Ok(updated) => {
                self.settings = updated;
                cx.notify();
            }
            Err(err) => {
                window.push_notification(
                    Notification::error(format!("更新设置失败: {err}")),
                    cx,
                );
            }
        }
    }

    pub(super) fn toggle_auto_start(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move {
                        tokio::task::spawn_blocking(move || service.set_auto_start(enabled))
                            .await?
                    }
                })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                match res {
                    Ok(Ok(updated)) => {
                        view.settings = updated;
                    }
                    Ok(Err(err)) => {
                        window.push_notification(
                            Notification::error(format!("更新开机自启失败: {err}")),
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

    fn commit_current_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.auto_update {
            return;
        }
        let val = self.current_image_input.read(cx).value().trim().to_string();
        if val == self.settings.current_image {
            return;
        }
        if val.is_empty() {
            self.update_settings(|s| s.current_image.clear(), window, cx);
            return;
        }

        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = service
                .spawn_bg({
                    let service = service.clone();
                    async move { service.apply_wallpaper_now(val).await }
                })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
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

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = AppPalette::from_window(window);

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.content_bg)
            .on_key_down(|event: &KeyDownEvent, window, _| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .when(!cfg!(target_os = "macos"), |this| {
                this.child(render_window_title_bar("偏好设置", palette))
            })
            .child(
                div()
                    .id("settings-window-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .pt(if cfg!(target_os = "macos") {
                        px(40.0)
                    } else {
                        px(18.0)
                    })
                    .px(px(20.0))
                    .pb(px(24.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(18.0))
                            .child(self.render_wallpaper_section(palette, cx))
                            .child(self.render_automation_section(palette, cx))
                            .child(self.render_storage_section(palette, cx)),
                    ),
            )
    }
}
