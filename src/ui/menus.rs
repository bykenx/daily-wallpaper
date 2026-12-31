use crate::ui::windows::{
    open_about_window, open_settings_window, WindowState,
};
use crate::{config, platform};
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::component::GlobalState;
use gpui_kit::{actions, App, KeyBinding, Menu, MenuItem, OsAction};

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

pub(super) fn setup_menus_and_actions(cx: &mut App) {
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
