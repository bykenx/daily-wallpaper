use super::layout::{
    format_bytes, render_settings_group, render_settings_row, render_settings_stacked_row,
};
use super::SettingsPage;
use crate::settings::SettingsPatch;
use crate::source;
use crate::ui::palette::AppPalette;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::time_field::TimeField;
use gpui_kit::component::{Disableable as _, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, relative, Context, FontWeight, SharedString};

impl SettingsPage {
    pub(super) fn render_wallpaper_section(
        &self,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sources_count = source::descriptions().iter().filter(|s| s.enabled).count();
        let mut rows = Vec::new();

        if sources_count > 1 {
            rows.push(
                render_settings_row(
                    "图片源",
                    None,
                    palette,
                    div()
                        .w(px(176.0))
                        .child(Select::new(&self.source_select).small())
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }

        rows.push(
            render_settings_row(
                "更高品质",
                Some("优先 4K 原图".into()),
                palette,
                Switch::new("switch-quality")
                    .checked(self.settings.quality_first)
                    .on_change(cx.listener(|this, checked: &bool, window, cx| {
                        this.apply_patch(
                            SettingsPatch {
                                quality_first: Some(*checked),
                                ..Default::default()
                            },
                            window,
                            cx,
                        );
                    }))
                    .into_any_element(),
            )
            .into_any_element(),
        );

        rows.push(
            render_settings_stacked_row(
                "当前图片地址",
                None,
                palette,
                Input::new(&self.current_image_input)
                    .disabled(self.settings.auto_update)
                    .into_any_element(),
            )
            .into_any_element(),
        );

        render_settings_group("壁纸与画质", palette, rows)
    }

    pub(super) fn render_automation_section(
        &self,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut rows = vec![render_settings_row(
            "每天自动更新",
            Some("到点自动切换，错过自动补更".into()),
            palette,
            Switch::new("switch-autoupdate")
                .checked(self.settings.auto_update)
                .on_change(cx.listener(|this, checked: &bool, window, cx| {
                    let time_to_update =
                        if *checked && this.settings.time_to_update.trim().is_empty() {
                            Some("09:00:00".to_string())
                        } else {
                            None
                        };
                    this.apply_patch(
                        SettingsPatch {
                            auto_update: Some(*checked),
                            time_to_update,
                            ..Default::default()
                        },
                        window,
                        cx,
                    );
                }))
                .into_any_element(),
        )
        .into_any_element()];

        if self.settings.auto_update {
            rows.push(
                render_settings_row(
                    "更新时间",
                    None,
                    palette,
                    TimeField::new(&self.time_field).small().into_any_element(),
                )
                .into_any_element(),
            );
        }

        rows.push(
            render_settings_row(
                "开机自启",
                Some("登录时静默启动".into()),
                palette,
                Switch::new("switch-autostart")
                    .checked(self.settings.auto_run_at_system_boot)
                    .on_change(cx.listener(|this, checked: &bool, window, cx| {
                        this.apply_patch(
                            SettingsPatch {
                                auto_run_at_system_boot: Some(*checked),
                                ..Default::default()
                            },
                            window,
                            cx,
                        );
                    }))
                    .into_any_element(),
            )
            .into_any_element(),
        );

        render_settings_group("自动更新与启动", palette, rows)
    }

    pub(super) fn render_storage_section(
        &self,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cache_desc = self.cache_stats.map(|stats| {
            SharedString::from(format!(
                "{} 张 · {}",
                stats.image_count,
                format_bytes(stats.total_bytes)
            ))
        });
        let can_keep_30 = self
            .cache_stats
            .map(|s| s.image_count > 30)
            .unwrap_or(false)
            && !self.cleaning_cache;
        let can_clear_all = self
            .cache_stats
            .map(|s| s.image_count > 0 || s.total_bytes > 0)
            .unwrap_or(false)
            && !self.cleaning_cache;

        let cache_row = div()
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
                            .text_color(palette.text_primary)
                            .child("本地壁纸缓存"),
                    )
                    .child(if let Some(desc) = cache_desc {
                        div()
                            .text_xs()
                            .line_height(relative(1.35))
                            .text_color(palette.text_muted)
                            .child(desc)
                            .into_any_element()
                    } else {
                        div()
                            .pt(px(2.0))
                            .text_color(palette.text_muted)
                            .child(Spinner::new().with_size(Size::XSmall))
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Button::new("btn-keep-30")
                            .small()
                            .label("仅保留 30 张")
                            .disabled(!can_keep_30)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_prune_cache(30, window, cx);
                            })),
                    )
                    .child(
                        Button::new("btn-clear-cache")
                            .small()
                            .danger()
                            .label("清空缓存")
                            .disabled(!can_clear_all)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_prune_cache(0, window, cx);
                            })),
                    ),
            )
            .into_any_element();

        render_settings_group("存储与缓存", palette, vec![cache_row])
    }
}
