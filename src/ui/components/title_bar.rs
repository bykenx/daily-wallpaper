use crate::ui::palette::AppPalette;
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, TitleBar, TITLE_BAR_HEIGHT};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Entity, FontWeight, MouseButton, SharedString, WindowControlArea,
};

/// Main window title bar for non-macOS platforms (Windows / Linux).
/// Combines the application menu bar (`AppMenuBar`), drag region, and native-style window controls.
#[allow(dead_code)]
pub fn render_main_title_bar(
    menu_bar: Entity<AppMenuBar>,
    palette: AppPalette,
) -> impl IntoElement {
    TitleBar::new()
        .bg(palette.toolbar_bg)
        .border_color(palette.hairline)
        .text_color(palette.text_primary)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .child(menu_bar),
        )
}

/// Secondary window title bar (Settings / Preview) for non-macOS platforms.
#[allow(dead_code)]
pub fn render_window_title_bar(
    title: impl Into<SharedString>,
    palette: AppPalette,
) -> impl IntoElement {
    TitleBar::new()
        .bg(palette.toolbar_bg)
        .border_color(palette.hairline)
        .text_color(palette.text_primary)
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.text_secondary)
                .child(title.into()),
        )
}

/// Dialog title bar (e.g. About window) with only a Close button for non-macOS platforms.
#[allow(dead_code)]
pub fn render_dialog_title_bar(
    title: impl Into<SharedString>,
    palette: AppPalette,
    cx: &App,
) -> impl IntoElement {
    let hover_bg = cx.theme().danger;
    let active_bg = cx.theme().danger_active;
    let hover_fg = cx.theme().danger_foreground;

    let close_btn = div()
        .id("dialog-window-close")
        .flex()
        .w(TITLE_BAR_HEIGHT)
        .h_full()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .text_color(palette.text_secondary)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .active(move |s| s.bg(active_bg).text_color(hover_fg))
        .when(cfg!(target_os = "windows"), |this| {
            this.window_control_area(WindowControlArea::Close)
        })
        .when(!cfg!(target_os = "windows"), |this| {
            this.on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                window.remove_window();
            })
        })
        .child(Icon::new(IconName::WindowClose).small());

    div()
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .flex_shrink_0()
        .flex()
        .items_center()
        .bg(palette.about_bg)
        .border_b_1()
        .border_color(palette.hairline)
        .text_color(palette.text_primary)
        .child(
            div()
                .id("dialog-title-bar-drag")
                .flex_1()
                .min_w_0()
                .h_full()
                .px(px(12.0))
                .flex()
                .items_center()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text_secondary)
                        .child(title.into()),
                ),
        )
        .child(close_btn)
}
