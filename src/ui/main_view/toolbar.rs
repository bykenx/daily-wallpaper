use super::MainView;
use crate::source;
use crate::ui::pages::Page;
use crate::ui::palette::AppPalette;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{div, hsla, px, Context, FontWeight, SharedString};

impl MainView {
    pub(super) fn render_toolbar(
        &self,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let local_state = self.local_page.read(cx);
        let local_count = local_state.loaded_count();
        let local_loading = local_state.is_loading();
        let local_select_mode = local_state.is_select_mode();
        let local_selected_count = local_state.selected_count();
        let local_all_selected = local_state.all_selected();
        let local_batch_deleting = local_state.is_batch_deleting();

        let (title, badge) = match self.page {
            Page::Home => ("今日精选", None),
            Page::More => ("在线图库", None),
            Page::Local => (
                "本地收藏",
                if local_select_mode {
                    Some(format!("已选 {local_selected_count} / {local_count}"))
                } else {
                    None
                },
            ),
        };

        let show_source_switcher = matches!(self.page, Page::Home | Page::More);
        let active_source = self.settings.effective_source().to_string();
        let home_loading = self.home_page.read(cx).is_loading();
        let gallery_loading = self.gallery_page.read(cx).is_loading();
        let active_loading = match self.page {
            Page::Home => home_loading,
            Page::More => gallery_loading,
            Page::Local => local_loading,
        };
        let show_refresh_icon = !(self.page == Page::Local && local_select_mode);

        div()
            .w_full()
            .h(px(52.0))
            .flex_shrink_0()
            .px(px(20.0))
            .bg(palette.toolbar_bg)
            .border_b_1()
            .border_color(palette.hairline)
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
                            .text_color(palette.text_primary)
                            .child(title),
                    )
                    .when_some(badge, |this, text| {
                        this.child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(palette.badge_bg)
                                .text_xs()
                                .text_color(palette.text_muted)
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
                        this.child(self.render_source_segmented(&active_source, palette, cx))
                    })
                    .when(
                        self.page == Page::Local && !local_select_mode && local_count > 0,
                        |this| {
                            this.child(
                                Button::new("toolbar-select-local")
                                    .ghost()
                                    .small()
                                    .label("选择")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.local_page
                                            .update(cx, |p, cx| p.enter_select_mode(cx));
                                    })),
                            )
                        },
                    )
                    .when(show_refresh_icon, |this| {
                        this.child(
                            div()
                                .id("toolbar-refresh-active")
                                .cursor_pointer()
                                .w(px(28.0))
                                .h(px(28.0))
                                .rounded(px(7.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(palette.text_secondary)
                                .hover(move |s| {
                                    s.bg(palette.hover_bg).text_color(palette.text_primary)
                                })
                                .tooltip(|window, cx| {
                                    let tip = if cfg!(target_os = "macos") {
                                        "刷新 (⌘R)"
                                    } else {
                                        "刷新 (Ctrl+R)"
                                    };
                                    Tooltip::new(tip).build(window, cx)
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.refresh_active_page(window, cx);
                                }))
                                .child(if active_loading {
                                    Spinner::new().with_size(Size::XSmall).into_any_element()
                                } else {
                                    Icon::new(AssetIcon::RefreshCw)
                                        .with_size(Size::Small)
                                        .into_any_element()
                                }),
                        )
                    })
                    .when(self.page == Page::Local && local_select_mode, |this| {
                        let mut del_btn = Button::new("toolbar-delete-selected")
                            .small()
                            .loading(local_batch_deleting)
                            .disabled(local_selected_count == 0 || local_batch_deleting)
                            .label(if local_selected_count > 0 {
                                format!("删除 ({local_selected_count})")
                            } else {
                                "删除".to_string()
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.local_page
                                    .update(cx, |p, cx| p.trigger_batch_delete(window, cx));
                            }));
                        if local_selected_count > 0 {
                            del_btn = del_btn.danger();
                        }

                        this.child(
                            Button::new("toolbar-select-all-local")
                                .ghost()
                                .small()
                                .label(if local_all_selected {
                                    "取消全选"
                                } else {
                                    "全选"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.local_page
                                        .update(cx, |p, cx| p.toggle_select_all(cx));
                                })),
                        )
                        .child(del_btn)
                        .child(
                            Button::new("toolbar-done-select-local")
                                .ghost()
                                .small()
                                .label("完成")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.local_page
                                        .update(cx, |p, cx| p.exit_select_mode(cx));
                                })),
                        )
                    }),
            )
    }

    fn render_source_segmented(
        &self,
        active_source: &str,
        palette: AppPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sources = source::descriptions();
        div()
            .p(px(2.0))
            .rounded(px(8.0))
            .bg(palette.segmented_bg)
            .flex()
            .items_center()
            .gap(px(2.0))
            .children(sources.into_iter().map(|src| {
                let selected = active_source == src.name;
                let name = src.name.to_string();
                let id = SharedString::from(format!("seg-src-{}", src.name));
                let short_label = match src.name {
                    "bing" => "Bing",
                    "spotlight" => "聚焦",
                    "wallhaven" => "Wallhaven",
                    _ => src.description,
                };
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
                        palette.segmented_active_bg
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.0)
                    })
                    .text_color(if selected {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    })
                    .when(selected && !palette.is_dark, |s| s.shadow_xs())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.switch_source_quick(name.clone(), window, cx);
                    }))
                    .child(short_label)
            }))
    }
}
