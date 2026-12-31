#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod config;
mod daemon;
mod db;
mod platform;
mod service;
mod settings;
mod source;
mod tray;
mod ui;

use crate::service::AppService;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    platform::init_app_identity();

    let is_ui_process = std::env::args().any(|arg| arg == "--ui");
    let start_in_background = std::env::args().any(|arg| arg == "--background");

    if is_ui_process {
        let service = match AppService::init_ui() {
            Ok(svc) => svc,
            Err(err) => {
                tracing::error!("初始化界面服务失败: {err}");
                std::process::exit(1);
            }
        };
        ui::run_ui_app(service);
    } else {
        let service = match AppService::init_daemon() {
            Ok(svc) => svc,
            Err(err) => {
                tracing::error!("初始化后台服务失败: {err}");
                std::process::exit(1);
            }
        };
        daemon::run_daemon(service, !start_in_background);
    }
}
