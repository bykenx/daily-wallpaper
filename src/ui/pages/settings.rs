use crate::service::auto_updater::normalize_update_time;
use crate::service::AppService;
use crate::settings::{Settings, SettingsPatch};
use crate::source;
use crate::ui::pages::format_time_for_input;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Icon, IconName, Sizable as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, hsla, px, relative, Context, Entity, FontWeight, KeyDownEvent, SharedString, Window,
};

#[derive(Clone)]
struct SettingsDraft {
    current_source: String,
    auto_run_at_system_boot: bool,
    auto_update: bool,
    quality_first: bool,
}

pub struct SettingsPage {
    service: AppService,
    draft: SettingsDraft,
    current_image_input: Entity<InputState>,
    time_input: Entity<InputState>,
}

impl SettingsPage {
    pub fn new(service: AppService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = service.settings();
        let draft = SettingsDraft {
            current_source: settings.effective_source().to_string(),
            auto_run_at_system_boot: settings.auto_run_at_system_boot,
            auto_update: settings.auto_update,
            quality_first: settings.quality_first,
        };

        let initial_image = settings.current_image.clone();
        let initial_time = format_time_for_input(&settings.time_to_update);

        let current_image_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("贴入图片链接或本地路径");
            if !initial_image.is_empty() {
                state.set_value(initial_image, window, cx);
            }
            state
        });

        let time_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("09:00");
            if !initial_time.is_empty() {
                state.set_value(initial_time, window, cx);
            }
            state
        });

        let mut page = Self {
            service,
            draft,
            current_image_input,
            time_input,
        };
        page.start_settings_sync(window, cx);
        page
    }

    fn start_settings_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut rx = self.service.subscribe_settings();
        let service = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let handle = service.spawn_bg(async move {
                    let ev = rx.recv().await;
                    (rx, ev)
                });
                let Ok((next_rx, ev)) = handle.await else {
                    break;
                };
                rx = next_rx;
                let Ok(ev) = ev else {
                    break;
                };
                let updated = ev.settings;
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

    pub fn sync_from_settings(
        &mut self,
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.draft = SettingsDraft {
            current_source: settings.effective_source().to_string(),
            auto_run_at_system_boot: settings.auto_run_at_system_boot,
            auto_update: settings.auto_update,
            quality_first: settings.quality_first,
        };
        let img_val = settings.current_image.clone();
        let time_val = format_time_for_input(&settings.time_to_update);
        self.current_image_input
            .update(cx, |state, cx| state.set_value(img_val, window, cx));
        self.time_input
            .update(cx, |state, cx| state.set_value(time_val, window, cx));
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let image_text = self.current_image_input.read(cx).value().trim().to_string();
        let time_text = self.time_input.read(cx).value().trim().to_string();

        let normalized_time = if self.draft.auto_update {
            if time_text.is_empty() {
                "09:00:00".to_string()
            } else if let Some((h, m)) = normalize_update_time(&time_text) {
                format!("{h:02}:{m:02}:00")
            } else {
                window.push_notification(
                    Notification::error("更新时间格式错误，请使用 HH:MM（例如 09:00）"),
                    cx,
                );
                return;
            }
        } else {
            String::new()
        };

        let patch = SettingsPatch {
            current_source: Some(self.draft.current_source.clone()),
            current_image: if self.draft.auto_update {
                None
            } else {
                Some(image_text)
            },
            auto_update: Some(self.draft.auto_update),
            time_to_update: Some(normalized_time),
            auto_run_at_system_boot: Some(self.draft.auto_run_at_system_boot),
            quality_first: Some(self.draft.quality_first),
            last_auto_update_date: None,
        };

        match self.service.update_settings(patch) {
            Ok(_) => {
                window.push_notification(Notification::success("偏好设置已保存"), cx);
                cx.notify();
            }
            Err(err) => {
                window.push_notification(
                    Notification::error(format!("保存设置失败: {err}")),
                    cx,
                );
            }
        }
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sources = source::descriptions();

        div()
            .id("settings-window-scroll")
            .size_full()
            .overflow_y_scroll()
            .bg(hsla(220.0 / 360.0, 0.16, 0.96, 0.96))
            .pt(px(40.0))
            .px(px(20.0))
            .pb(px(22.0))
            .on_key_down(|event: &KeyDownEvent, window, _| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                .child(render_settings_group(
                    "壁纸来源与画质",
                    vec![
                        render_settings_row(
                            "图片源",
                            "选择每日精选与在线图库的壁纸来源",
                            div()
                                .flex()
                                .gap(px(8.0))
                                .children(sources.into_iter().map(|src| {
                                    let selected = self.draft.current_source == src.name;
                                    let name = src.name.to_string();
                                    let btn_id =
                                        SharedString::from(format!("settings-src-{}", src.name));
                                    let mut btn = Button::new(btn_id)
                                        .small()
                                        .label(src.description)
                                        .disabled(!src.enabled)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.draft.current_source = name.clone();
                                            cx.notify();
                                        }));
                                    if selected {
                                        btn = btn.primary();
                                    }
                                    btn
                                }))
                                .into_any_element(),
                        )
                        .into_any_element(),
                        render_settings_row(
                            "更高品质",
                            "优先下载高清原图（Bing 4K UHD / Unsplash Raw）",
                            Switch::new("switch-quality")
                                .checked(self.draft.quality_first)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.draft.quality_first = *checked;
                                    cx.notify();
                                }))
                                .into_any_element(),
                        )
                        .into_any_element(),
                        render_settings_stacked_row(
                            "当前图片地址",
                            if self.draft.auto_update {
                                "开启每日自动更新时由系统自动管理"
                            } else {
                                "可手动输入图片 URL 或本地路径，保存后立即应用"
                            },
                            Input::new(&self.current_image_input)
                                .disabled(self.draft.auto_update)
                                .into_any_element(),
                        )
                        .into_any_element(),
                    ],
                ))
                .child(render_settings_group("自动更新与启动", {
                    let mut rows = vec![render_settings_row(
                        "每天自动更新",
                        "到达设定时间自动切换当日壁纸（休眠错过将自动补更）",
                        Switch::new("switch-autoupdate")
                            .checked(self.draft.auto_update)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.draft.auto_update = *checked;
                                cx.notify();
                            }))
                            .into_any_element(),
                    )
                    .into_any_element()];

                    if self.draft.auto_update {
                        rows.push(
                            render_settings_row(
                                "更新时间",
                                "24 小时制格式，例如 09:00",
                                div()
                                    .w(px(130.0))
                                    .child(Input::new(&self.time_input))
                                    .into_any_element(),
                            )
                            .into_any_element(),
                        );
                    }

                    rows.push(
                        render_settings_row(
                            "开机自启",
                            "登录系统后自动在菜单栏静默运行",
                            Switch::new("switch-autostart")
                                .checked(self.draft.auto_run_at_system_boot)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.draft.auto_run_at_system_boot = *checked;
                                    cx.notify();
                                }))
                                .into_any_element(),
                        )
                        .into_any_element(),
                    );
                    rows
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.0))
                        .child(
                            Button::new("reset-settings")
                                .ghost()
                                .small()
                                .label("恢复当前配置")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let current = this.service.settings();
                                    this.sync_from_settings(&current, window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-settings")
                                .primary()
                                .small()
                                .icon(Icon::new(IconName::Check))
                                .label("保存设置")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save(window, cx);
                                })),
                        ),
                ),
        )
    }
}

fn render_settings_group(title: &'static str, rows: Vec<gpui_kit::AnyElement>) -> impl IntoElement {
    let mut group_box = div()
        .w_full()
        .rounded(px(12.0))
        .bg(hsla(0.0, 0.0, 1.0, 1.0))
        .border_1()
        .border_color(hsla(220.0 / 360.0, 0.14, 0.90, 1.0))
        .flex()
        .flex_col();

    let count = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        group_box = group_box.child(row);
        if idx + 1 < count {
            group_box = group_box.child(
                div()
                    .mx(px(16.0))
                    .h(px(1.0))
                    .bg(hsla(220.0 / 360.0, 0.14, 0.93, 1.0)),
            );
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .px(px(4.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hsla(220.0 / 360.0, 0.10, 0.48, 1.0))
                .child(title),
        )
        .child(group_box)
}

fn render_settings_row(
    title: &'static str,
    desc: &'static str,
    control: gpui_kit::AnyElement,
) -> impl IntoElement {
    div()
        .px(px(16.0))
        .py(px(13.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(hsla(222.0 / 360.0, 0.35, 0.15, 1.0))
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .line_height(relative(1.35))
                        .text_color(hsla(220.0 / 360.0, 0.10, 0.50, 1.0))
                        .child(desc),
                ),
        )
        .child(control)
}

fn render_settings_stacked_row(
    title: &'static str,
    desc: &'static str,
    control: gpui_kit::AnyElement,
) -> impl IntoElement {
    div()
        .px(px(16.0))
        .py(px(13.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(hsla(222.0 / 360.0, 0.35, 0.15, 1.0))
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(hsla(220.0 / 360.0, 0.10, 0.50, 1.0))
                        .child(desc),
                ),
        )
        .child(control)
}
