#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod config;
mod db;
mod platform;
mod service;
mod settings;
mod source;
mod ui;

use crate::service::AppService;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let start_in_background = std::env::args().any(|arg| arg == "--background");

    let service = match AppService::init() {
        Ok(svc) => svc,
        Err(err) => {
            tracing::error!("初始化应用服务失败: {err}");
            std::process::exit(1);
        }
    };

    ui::run_app(service, !start_in_background);
}
