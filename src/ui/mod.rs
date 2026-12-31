pub mod components;
pub mod image_decode;
mod menus;
pub mod pages;
pub mod palette;
pub mod views;
mod windows;

pub use windows::{open_preview_window, open_settings_window};

use crate::platform;
use crate::service::AppService;
use gpui_kit::{App, QuitMode};
use windows::WindowState;

/// Runs the ephemeral GPUI desktop interface process (`--ui`).
/// Automatically terminates when the last window closes so all GPU/UI memory is freed.
pub fn run_ui_app(service: AppService) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            cx.set_quit_mode(QuitMode::LastWindowClosed);

            cx.set_global(WindowState {
                service,
                main_window: None,
                preview_window: None,
                settings_window: None,
                about_window: None,
            });

            menus::setup_menus_and_actions(cx);
            platform::set_dock_visible(true);
            windows::open_or_focus_window(cx);
        });
}
