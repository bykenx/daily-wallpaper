pub mod about;
pub mod components;
pub mod image_decode;
pub mod main_view;
pub mod pages;
pub mod palette;
pub mod preview;
pub mod tray;

use crate::service::AppService;
use crate::ui::about::AboutView;
use crate::ui::main_view::MainView;
use crate::ui::pages::settings::SettingsPage;
use crate::ui::preview::{PreviewSession, PreviewView};
use crate::{config, platform};
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::component::GlobalState;
use gpui_kit::{
    actions, px, size, AnyWindowHandle, App, AppContext as _, Bounds, Global, KeyBinding, Menu,
    MenuItem, OsAction, QuitMode, TitlebarOptions, WeakEntity, WindowBackgroundAppearance,
    WindowBounds, WindowOptions,
};

actions!(
    daily_wallpaper,
    [
        About,
        OpenSettings,
        HideApp,
        QuitApp,
        RefreshToday,
        RefreshCurrentPage,
        OpenCacheDir,
        CloseActiveWindow,
        MinimizeActiveWindow,
    ]
);

struct WindowState {
    service: AppService,
    main_window: Option<(AnyWindowHandle, WeakEntity<MainView>)>,
    preview_window: Option<(AnyWindowHandle, WeakEntity<PreviewView>)>,
    settings_window: Option<AnyWindowHandle>,
    about_window: Option<AnyWindowHandle>,
}

impl Global for WindowState {}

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

            setup_menus_and_actions(cx);
            platform::set_dock_visible(true);
            open_or_focus_window(cx);
        });
}

fn build_key_bindings() -> Vec<KeyBinding> {
    #[cfg(target_os = "macos")]
    {
        vec![
            KeyBinding::new("cmd-,", OpenSettings, None),
            KeyBinding::new("cmd-h", HideApp, None),
            KeyBinding::new("cmd-q", QuitApp, None),
            KeyBinding::new("cmd-w", CloseActiveWindow, None),
            KeyBinding::new("cmd-m", MinimizeActiveWindow, None),
            KeyBinding::new("cmd-r", RefreshCurrentPage, None),
            KeyBinding::new("cmd-shift-r", RefreshToday, None),
        ]
    }
    #[cfg(not(target_os = "macos"))]
    {
        vec![
            KeyBinding::new("ctrl-,", OpenSettings, None),
            KeyBinding::new("ctrl-q", QuitApp, None),
            KeyBinding::new("ctrl-w", CloseActiveWindow, None),
            KeyBinding::new("ctrl-m", MinimizeActiveWindow, None),
            KeyBinding::new("ctrl-r", RefreshCurrentPage, None),
            KeyBinding::new("ctrl-shift-r", RefreshToday, None),
            KeyBinding::new("f5", RefreshCurrentPage, None),
        ]
    }
}

fn setup_menus_and_actions(cx: &mut App) {
    cx.bind_keys(build_key_bindings());

    cx.on_action(|_: &About, cx| {
        open_about_window(cx);
    });

    cx.on_action(|_: &OpenSettings, cx| {
        open_settings_window(cx);
    });

    cx.on_action(|_: &HideApp, cx| {
        cx.hide();
    });

    cx.on_action(|_: &QuitApp, cx| {
        cx.quit();
    });

    cx.on_action(|_: &RefreshToday, cx| {
        trigger_refresh_today_wallpaper(cx);
    });

    cx.on_action(|_: &RefreshCurrentPage, cx| {
        if let Some((handle, view)) = cx.global::<WindowState>().main_window.clone() {
            if let Some(entity) = view.upgrade() {
                let _ = handle.update(cx, |_, window, cx| {
                    entity.update(cx, |v, cx| v.refresh_active_page(window, cx));
                });
            }
        }
    });

    cx.on_action(|_: &OpenCacheDir, _| {
        let _ = config::ensure_app_dirs();
        platform::open_directory(&config::images_dir());
    });

    cx.on_action(|_: &CloseActiveWindow, cx| {
        if let Some(win) = cx.active_window() {
            let _ = win.update(cx, |_, window, _| {
                window.remove_window();
            });
        }
    });

    cx.on_action(|_: &MinimizeActiveWindow, cx| {
        if let Some(win) = cx.active_window() {
            let _ = win.update(cx, |_, window, _| {
                window.minimize_window();
            });
        }
    });

    cx.set_menus(build_app_menus());
    GlobalState::global_mut(cx).set_app_menus(
        build_app_menus()
            .into_iter()
            .map(Menu::owned)
            .collect(),
    );
}

fn build_app_menus() -> Vec<Menu> {
    let mut app_items = vec![
        MenuItem::action("关于每日壁纸", About),
        MenuItem::separator(),
        MenuItem::action("偏好设置…", OpenSettings),
        MenuItem::separator(),
    ];
    #[cfg(target_os = "macos")]
    app_items.push(MenuItem::action("隐藏每日壁纸", HideApp));
    app_items.push(MenuItem::action("退出每日壁纸", QuitApp));

    vec![
        Menu {
            name: "每日壁纸".into(),
            items: app_items,
            disabled: false,
        },
        Menu {
            name: "壁纸".into(),
            items: vec![
                MenuItem::action("立即更新", RefreshToday),
                MenuItem::action("刷新当前页面", RefreshCurrentPage),
                MenuItem::action("打开壁纸缓存目录", OpenCacheDir),
                MenuItem::separator(),
                MenuItem::action("关闭窗口", CloseActiveWindow),
            ],
            disabled: false,
        },
        Menu {
            name: "编辑".into(),
            items: vec![
                MenuItem::os_action("撤销", Undo, OsAction::Undo),
                MenuItem::os_action("重做", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("剪切", Cut, OsAction::Cut),
                MenuItem::os_action("复制", Copy, OsAction::Copy),
                MenuItem::os_action("粘贴", Paste, OsAction::Paste),
                MenuItem::os_action("全选", SelectAll, OsAction::SelectAll),
            ],
            disabled: false,
        },
        Menu {
            name: "窗口".into(),
            items: vec![MenuItem::action("最小化", MinimizeActiveWindow)],
            disabled: false,
        },
    ]
}

fn trigger_refresh_today_wallpaper(cx: &mut App) {
    let service = cx.global::<WindowState>().service.clone();
    service.spawn_bg({
        let service = service.clone();
        async move {
            match service.fetch_today().await {
                Ok(item) => {
                    let quality = service.settings().quality_first;
                    let url = item.preferred_url(quality).to_string();
                    if !url.is_empty() {
                        if let Err(err) = service.apply_wallpaper_now(url).await {
                            tracing::error!("立即更新壁纸失败: {err}");
                        }
                    }
                }
                Err(err) => tracing::error!("获取今日壁纸失败: {err}"),
            }
        }
    });
}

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
        cx.new(|cx| SettingsPage::new(service, window, cx))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_bindings_parse_without_panic() {
        assert!(!build_key_bindings().is_empty());
        // Verify non-macOS keystrokes also parse on any host OS.
        let _ = KeyBinding::new("ctrl-,", OpenSettings, None);
        let _ = KeyBinding::new("ctrl-q", QuitApp, None);
        let _ = KeyBinding::new("ctrl-w", CloseActiveWindow, None);
        let _ = KeyBinding::new("ctrl-m", MinimizeActiveWindow, None);
        let _ = KeyBinding::new("ctrl-r", RefreshCurrentPage, None);
        let _ = KeyBinding::new("ctrl-shift-r", RefreshToday, None);
        let _ = KeyBinding::new("f5", RefreshCurrentPage, None);
    }
}
