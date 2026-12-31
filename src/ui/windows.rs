use crate::platform;
use crate::service::AppService;
use crate::ui::views::about::AboutView;
use crate::ui::views::main::MainView;
use crate::ui::views::preview::{PreviewSession, PreviewView};
use crate::ui::views::settings::SettingsView;
use gpui_kit::{
    px, size, AnyWindowHandle, App, AppContext as _, Bounds, Global, TitlebarOptions, WeakEntity,
    WindowBackgroundAppearance, WindowBounds, WindowOptions,
};

pub(super) struct WindowState {
    pub(super) service: AppService,
    pub(super) main_window: Option<(AnyWindowHandle, WeakEntity<MainView>)>,
    pub(super) preview_window: Option<(AnyWindowHandle, WeakEntity<PreviewView>)>,
    pub(super) settings_window: Option<AnyWindowHandle>,
    pub(super) about_window: Option<AnyWindowHandle>,
}

impl Global for WindowState {}

pub fn open_or_focus_window(cx: &mut App) {
    if let Some((handle, _)) = cx.global::<WindowState>().main_window.clone() {
        let still_alive = handle
            .update(cx, |_, window, _| {
                platform::set_dock_visible(true);
                window.activate_window();
            })
            .is_ok();
        if still_alive {
            return;
        }
        cx.global_mut::<WindowState>().main_window = None;
    }

    spawn_main_window(cx);
}

fn default_window_background() -> WindowBackgroundAppearance {
    if cfg!(target_os = "macos") {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

fn spawn_main_window(cx: &mut App) {
    let service = cx.global::<WindowState>().service.clone();
    let bounds = Bounds::centered(None, size(px(1100.0), px(720.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: if cfg!(target_os = "macos") {
                None
            } else {
                Some("Daily Wallpaper".into())
            },
            appears_transparent: true,
            ..Default::default()
        }),
        app_owns_titlebar_drag: !cfg!(target_os = "macos"),
        window_background: default_window_background(),
        window_min_size: Some(size(px(820.0), px(560.0))),
        ..Default::default()
    };

    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| MainView::new(service, window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, entity)) => {
                platform::apply_app_icon_to_windows();
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().main_window = Some((handle, entity.downgrade()));
                });
            }
            Err(err) => {
                tracing::error!("打开主窗口失败: {err}");
            }
        }
    })
    .detach();
}

pub fn open_settings_window(cx: &mut App) {
    if let Some(handle) = cx.global::<WindowState>().settings_window {
        let still_alive = handle
            .update(cx, |_, window, _| {
                platform::set_dock_visible(true);
                window.activate_window();
            })
            .is_ok();
        if still_alive {
            return;
        }
        cx.global_mut::<WindowState>().settings_window = None;
    }

    let service = cx.global::<WindowState>().service.clone();
    let bounds = Bounds::centered(None, size(px(540.0), px(580.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("偏好设置".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        app_owns_titlebar_drag: !cfg!(target_os = "macos"),
        window_background: default_window_background(),
        window_min_size: Some(size(px(460.0), px(420.0))),
        ..Default::default()
    };

    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| SettingsView::new(service, window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, _)) => {
                platform::apply_app_icon_to_windows();
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().settings_window = Some(handle);
                });
            }
            Err(err) => {
                tracing::error!("打开偏好设置窗口失败: {err}");
            }
        }
    })
    .detach();
}

pub fn open_preview_window(session: PreviewSession, cx: &mut App) {
    if let Some((handle, weak_entity)) = cx.global::<WindowState>().preview_window.clone() {
        if let Some(entity) = weak_entity.upgrade() {
            let session_clone = session.clone();
            let still_alive = handle
                .update(cx, |_, window, cx| {
                    entity.update(cx, |view, cx| {
                        view.set_session(session_clone, cx);
                    });
                    platform::set_dock_visible(true);
                    window.activate_window();
                })
                .is_ok();
            if still_alive {
                return;
            }
        }
        cx.global_mut::<WindowState>().preview_window = None;
    }

    let service = cx.global::<WindowState>().service.clone();
    let preview_height = if cfg!(target_os = "macos") {
        px(592.0)
    } else {
        px(626.0)
    };
    let bounds = Bounds::centered(None, size(px(960.0), preview_height), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("壁纸预览".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        app_owns_titlebar_drag: !cfg!(target_os = "macos"),
        window_background: default_window_background(),
        window_min_size: Some(size(px(640.0), px(420.0))),
        ..Default::default()
    };

    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| PreviewView::new(service, session, window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, entity)) => {
                platform::apply_app_icon_to_windows();
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().preview_window =
                        Some((handle, entity.downgrade()));
                });
            }
            Err(err) => {
                tracing::error!("打开预览窗口失败: {err}");
            }
        }
    })
    .detach();
}

pub fn open_about_window(cx: &mut App) {
    if let Some(handle) = cx.global::<WindowState>().about_window {
        let still_alive = handle
            .update(cx, |_, window, _| {
                platform::set_dock_visible(true);
                window.activate_window();
            })
            .is_ok();
        if still_alive {
            return;
        }
        cx.global_mut::<WindowState>().about_window = None;
    }

    let about_height = if cfg!(target_os = "macos") {
        px(210.0)
    } else {
        px(236.0)
    };
    let bounds = Bounds::centered(None, size(px(300.0), about_height), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: if cfg!(target_os = "macos") {
                None
            } else {
                Some("关于每日壁纸".into())
            },
            appears_transparent: true,
            ..Default::default()
        }),
        app_owns_titlebar_drag: !cfg!(target_os = "macos"),
        window_background: default_window_background(),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };

    let task = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| AboutView::new(window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, _)) => {
                platform::apply_app_icon_to_windows();
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().about_window = Some(handle);
                });
            }
            Err(err) => {
                tracing::error!("打开关于窗口失败: {err}");
            }
        }
    })
    .detach();
}
