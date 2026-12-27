use crate::platform;
use crate::service::AppService;
use crate::settings::SettingsPatch;
use crate::ui::tray::{TrayCommand, TrayController};
use std::process::{Child, Command};

/// Runs the ultra-lightweight background tray daemon without initializing GPUI or Metal.
/// Opens the GPUI interface on demand by spawning `daily_wallpaper --ui` as a child process;
/// when the user closes all windows, the child exits and 100% of GPU/UI memory is reclaimed.
pub fn run_daemon(service: AppService, open_on_launch: bool) {
    platform::prepare_tray_environment();
    platform::init_tray_daemon();

    let initial = service.settings();
    let (tray, tray_rx) =
        match TrayController::new(initial.auto_run_at_system_boot, initial.auto_update) {
            Ok(pair) => pair,
            Err(err) => {
                tracing::error!("初始化系统托盘失败: {err}");
                return;
            }
        };

    let mut settings_rx = service.subscribe_settings();
    let mut ui_child: Option<Child> = None;

    if open_on_launch {
        open_or_focus_ui(&mut ui_child);
    }

    let ui_child_cell = std::cell::RefCell::new(ui_child);

    platform::run_tray_daemon(
        || {
            // Reap exited UI child promptly to avoid zombie processes
            {
                let mut child_guard = ui_child_cell.borrow_mut();
                if let Some(child) = child_guard.as_mut() {
                    if let Ok(Some(_)) = child.try_wait() {
                        *child_guard = None;
                    }
                }
            }

            // Sync tray checkmarks when settings change (including reloads from `--ui`)
            loop {
                match settings_rx.try_recv() {
                    Ok(ev) => {
                        tray.sync_checked(
                            ev.settings.auto_run_at_system_boot,
                            ev.settings.auto_update,
                        );
                    }
                    Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {
                        let cur = service.settings();
                        tray.sync_checked(cur.auto_run_at_system_boot, cur.auto_update);
                    }
                    Err(_) => break,
                }
            }

            // Process tray clicks and context menu commands
            while let Ok(cmd) = tray_rx.try_recv() {
                match cmd {
                    TrayCommand::OpenOrToggleWindow => {
                        let mut child_guard = ui_child_cell.borrow_mut();
                        open_or_focus_ui(&mut child_guard);
                    }
                    TrayCommand::ToggleAutoStart => {
                        let checked = tray.is_autostart_checked();
                        if let Err(err) = service.update_settings(SettingsPatch {
                            auto_run_at_system_boot: Some(checked),
                            ..Default::default()
                        }) {
                            tracing::error!("更新开机自启失败: {err}");
                        }
                    }
                    TrayCommand::ToggleAutoUpdate => {
                        let checked = tray.is_auto_update_checked();
                        if let Err(err) = service.update_settings(SettingsPatch {
                            auto_update: Some(checked),
                            ..Default::default()
                        }) {
                            tracing::error!("更新自动切换失败: {err}");
                        }
                    }
                    TrayCommand::RefreshTodayNow => {
                        let svc = service.clone();
                        service.spawn_bg(async move {
                            match svc.fetch_today().await {
                                Ok(item) => {
                                    let quality = svc.settings().quality_first;
                                    let url = item.preferred_url(quality).to_string();
                                    if !url.is_empty() {
                                        if let Err(err) = svc.apply_wallpaper_now(url).await {
                                            tracing::error!("立即更新壁纸失败: {err}");
                                        }
                                    }
                                }
                                Err(err) => tracing::error!("获取今日壁纸失败: {err}"),
                            }
                        });
                    }
                    TrayCommand::Quit => {
                        let mut child_guard = ui_child_cell.borrow_mut();
                        if let Some(mut child) = child_guard.take() {
                            let _ = child.kill();
                            let _ = child.wait();
                        }
                        platform::stop_tray_daemon();
                        return;
                    }
                }
            }
        },
        || {
            let mut child_guard = ui_child_cell.borrow_mut();
            open_or_focus_ui(&mut child_guard);
        },
    );

    // Ensure child is cleaned up if the run loop terminates externally
    let mut child_guard = ui_child_cell.borrow_mut();
    if let Some(mut child) = child_guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn open_or_focus_ui(ui_child: &mut Option<Child>) {
    if let Some(child) = ui_child.as_mut() {
        match child.try_wait() {
            Ok(None) => {
                // Already running — bring the UI process to front
                let _ = platform::activate_pid(child.id());
                return;
            }
            _ => {
                *ui_child = None;
            }
        }
    }

    match std::env::current_exe() {
        Ok(exe) => match Command::new(exe).arg("--ui").spawn() {
            Ok(child) => {
                *ui_child = Some(child);
            }
            Err(err) => {
                tracing::error!("启动界面进程失败: {err}");
            }
        },
        Err(err) => {
            tracing::error!("获取可执行文件路径失败: {err}");
        }
    }
}
