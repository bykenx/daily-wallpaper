pub mod about;
pub mod components;
pub mod main_view;
pub mod pages;
pub mod preview_window;
pub mod tray;

use crate::service::AppService;
use crate::settings::SettingsPatch;
use crate::ui::about::AboutView;
use crate::ui::main_view::MainView;
use crate::ui::pages::settings::SettingsPage;
use crate::ui::preview_window::{PreviewRequest, PreviewView};
use crate::ui::tray::{TrayCommand, TrayController};
use crate::{config, platform};
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::{
    actions, px, size, AnyWindowHandle, App, AppContext as _, Bounds, Entity, Global, KeyBinding,
    Menu, MenuItem, OsAction, QuitMode, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions,
};
use std::time::Duration;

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
    main_window: Option<(AnyWindowHandle, Entity<MainView>)>,
    preview_window: Option<(AnyWindowHandle, Entity<PreviewView>)>,
    settings_window: Option<AnyWindowHandle>,
    about_window: Option<AnyWindowHandle>,
    tray: Option<TrayController>,
    dock_visible: bool,
    opening_window: bool,
}

impl Global for WindowState {}

pub fn run_app(service: AppService, open_on_launch: bool) {
    platform::prepare_tray_environment();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);

            // Keep the process alive in the system tray even when all windows are closed
            cx.set_quit_mode(QuitMode::Explicit);

            let initial = service.settings();
            let (tray_opt, rx_opt) =
                match TrayController::new(initial.auto_run_at_system_boot, initial.auto_update) {
                    Ok((ctrl, rx)) => (Some(ctrl), Some(rx)),
                    Err(err) => {
                        tracing::error!("初始化系统托盘失败: {err}");
                        (None, None)
                    }
                };

            cx.set_global(WindowState {
                service: service.clone(),
                main_window: None,
                preview_window: None,
                settings_window: None,
                about_window: None,
                tray: tray_opt,
                dock_visible: open_on_launch,
                opening_window: false,
            });

            setup_menus_and_actions(cx);

            if !open_on_launch {
                platform::set_dock_visible(false);
            }

            // Sync settings changes back to tray checkmarks
            let mut settings_rx = service.subscribe_settings();
            let svc_sync = service.clone();
            cx.spawn(async move |cx| {
                loop {
                    let handle = svc_sync.spawn_bg(async move {
                        let ev = settings_rx.recv().await;
                        (settings_rx, ev)
                    });
                    let Ok((next_rx, ev)) = handle.await else {
                        break;
                    };
                    settings_rx = next_rx;
                    let Ok(ev) = ev else {
                        break;
                    };
                    let _ = cx.update(|cx| {
                        if let Some(tray) = &cx.global::<WindowState>().tray {
                            tray.sync_checked(
                                ev.settings.auto_run_at_system_boot,
                                ev.settings.auto_update,
                            );
                        }
                    });
                }
            })
            .detach();

            // Poll tray commands & sync macOS Dock visibility when all windows close
            cx.spawn(async move |cx| {
                loop {
                    if let Some(rx) = &rx_opt {
                        while let Ok(cmd) = rx.try_recv() {
                            let should_quit = cx.update(|cx| handle_tray_command(cmd, cx));
                            if should_quit {
                                return;
                            }
                        }
                    }

                    cx.update(|cx| {
                        let has_windows = !cx.windows().is_empty();
                        let state = cx.global_mut::<WindowState>();
                        if !has_windows && state.dock_visible && !state.opening_window {
                            state.dock_visible = false;
                            state.main_window = None;
                            state.preview_window = None;
                            state.settings_window = None;
                            state.about_window = None;
                            platform::set_dock_visible(false);
                        }
                    });

                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                }
            })
            .detach();

            if open_on_launch {
                open_or_focus_window(cx);
            }
        });
}

fn setup_menus_and_actions(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-q", QuitApp, None),
        KeyBinding::new("cmd-w", CloseActiveWindow, None),
        KeyBinding::new("cmd-m", MinimizeActiveWindow, None),
        KeyBinding::new("cmd-r", RefreshCurrentPage, None),
        KeyBinding::new("cmd-shift-r", RefreshToday, None),
    ]);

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
            let _ = handle.update(cx, |_, window, cx| {
                view.update(cx, |v, cx| v.refresh_active_page(window, cx));
            });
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

    cx.set_menus(vec![
        Menu {
            name: "每日壁纸".into(),
            items: vec![
                MenuItem::action("关于每日壁纸", About),
                MenuItem::separator(),
                MenuItem::action("偏好设置…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("隐藏每日壁纸", HideApp),
                MenuItem::action("退出每日壁纸", QuitApp),
            ],
            disabled: false,
        },
        Menu {
            name: "壁纸".into(),
            items: vec![
                MenuItem::action("立即更新今日壁纸", RefreshToday),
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
    ]);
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

fn handle_tray_command(cmd: TrayCommand, cx: &mut App) -> bool {
    match cmd {
        TrayCommand::OpenOrToggleWindow => {
            toggle_or_focus_window(cx);
            false
        }
        TrayCommand::OpenWindow => {
            open_or_focus_window(cx);
            false
        }
        TrayCommand::ToggleAutoStart => {
            let state = cx.global::<WindowState>();
            let checked = state
                .tray
                .as_ref()
                .map(|t| t.is_autostart_checked())
                .unwrap_or_else(|| !state.service.settings().auto_run_at_system_boot);
            let service = state.service.clone();
            if let Err(err) = service.update_settings(SettingsPatch {
                auto_run_at_system_boot: Some(checked),
                ..Default::default()
            }) {
                tracing::error!("更新开机自启失败: {err}");
            }
            false
        }
        TrayCommand::ToggleAutoUpdate => {
            let state = cx.global::<WindowState>();
            let checked = state
                .tray
                .as_ref()
                .map(|t| t.is_auto_update_checked())
                .unwrap_or_else(|| !state.service.settings().auto_update);
            let service = state.service.clone();
            if let Err(err) = service.update_settings(SettingsPatch {
                auto_update: Some(checked),
                ..Default::default()
            }) {
                tracing::error!("更新自动切换失败: {err}");
            }
            false
        }
        TrayCommand::RefreshTodayNow => {
            trigger_refresh_today_wallpaper(cx);
            false
        }
        TrayCommand::Quit => {
            cx.quit();
            true
        }
    }
}

fn toggle_or_focus_window(cx: &mut App) {
    let existing = cx.global::<WindowState>().main_window.clone();
    if let Some((handle, _)) = existing {
        let is_open = handle
            .update(cx, |_, window, cx| {
                if window.is_window_active() {
                    window.remove_window();
                    cx.global_mut::<WindowState>().main_window = None;
                } else {
                    platform::set_dock_visible(true);
                    window.activate_window();
                }
            })
            .is_ok();
        if is_open {
            return;
        }
        cx.global_mut::<WindowState>().main_window = None;
    }

    open_or_focus_window(cx);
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

fn spawn_main_window(cx: &mut App) {
    let service = cx.global::<WindowState>().service.clone();
    let bounds = Bounds::centered(None, size(px(1100.0), px(720.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(size(px(820.0), px(560.0))),
        ..Default::default()
    };

    {
        let state = cx.global_mut::<WindowState>();
        state.opening_window = true;
        state.dock_visible = true;
    }
    platform::set_dock_visible(true);
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| MainView::new(service, window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, entity)) => {
                cx.update(|cx| {
                    let state = cx.global_mut::<WindowState>();
                    state.main_window = Some((handle, entity));
                    state.opening_window = false;
                });
            }
            Err(err) => {
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().opening_window = false;
                });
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
    let bounds = Bounds::centered(None, size(px(540.0), px(520.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("偏好设置".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(size(px(460.0), px(420.0))),
        ..Default::default()
    };

    {
        let state = cx.global_mut::<WindowState>();
        state.opening_window = true;
        state.dock_visible = true;
    }
    platform::set_dock_visible(true);
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| SettingsPage::new(service, window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, _)) => {
                cx.update(|cx| {
                    let state = cx.global_mut::<WindowState>();
                    state.settings_window = Some(handle);
                    state.opening_window = false;
                });
            }
            Err(err) => {
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().opening_window = false;
                });
                tracing::error!("打开偏好设置窗口失败: {err}");
            }
        }
    })
    .detach();
}

pub fn open_preview_window(req: PreviewRequest, cx: &mut App) {
    if let Some((handle, entity)) = cx.global::<WindowState>().preview_window.clone() {
        let req_clone = req.clone();
        let still_alive = handle
            .update(cx, |_, window, cx| {
                entity.update(cx, |view, cx| {
                    view.set_request(req_clone, cx);
                });
                platform::set_dock_visible(true);
                window.activate_window();
            })
            .is_ok();
        if still_alive {
            return;
        }
        cx.global_mut::<WindowState>().preview_window = None;
    }

    let service = cx.global::<WindowState>().service.clone();
    let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("壁纸预览".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_min_size: Some(size(px(640.0), px(420.0))),
        ..Default::default()
    };

    {
        let state = cx.global_mut::<WindowState>();
        state.opening_window = true;
        state.dock_visible = true;
    }
    platform::set_dock_visible(true);
    let task = gpui_kit::open_window(options, cx, move |_, cx| {
        cx.new(|cx| PreviewView::new(service, req, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, entity)) => {
                cx.update(|cx| {
                    let state = cx.global_mut::<WindowState>();
                    state.preview_window = Some((handle, entity));
                    state.opening_window = false;
                });
            }
            Err(err) => {
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().opening_window = false;
                });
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

    let bounds = Bounds::centered(None, size(px(300.0), px(210.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };

    {
        let state = cx.global_mut::<WindowState>();
        state.opening_window = true;
        state.dock_visible = true;
    }
    platform::set_dock_visible(true);
    let task = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| AboutView::new(window, cx))
    });

    cx.spawn(async move |cx| {
        match task.await {
            Ok((handle, _)) => {
                cx.update(|cx| {
                    let state = cx.global_mut::<WindowState>();
                    state.about_window = Some(handle);
                    state.opening_window = false;
                });
            }
            Err(err) => {
                cx.update(|cx| {
                    cx.global_mut::<WindowState>().opening_window = false;
                });
                tracing::error!("打开关于窗口失败: {err}");
            }
        }
    })
    .detach();
}
