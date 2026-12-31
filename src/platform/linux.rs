use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn set_start_at_login(start_at_login: bool) -> bool {
    let autostart_dir = xdg_config_dir().join("autostart");
    let desktop_path = autostart_dir.join("daily-wallpaper.desktop");

    if start_at_login {
        if fs::create_dir_all(&autostart_dir).is_err() {
            return false;
        }
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let content = format!(
            "[Desktop Entry]\nName=Daily Wallpaper\nGenericName=Daily Wallpaper\nExec={} --background\nTerminal=false\nType=Application\nX-GNOME-Autostart-enabled=true\nX-GNOME-Autostart-Delay=10\n",
            exe.display()
        );
        fs::write(&desktop_path, content).is_ok()
    } else if desktop_path.exists() {
        fs::remove_file(&desktop_path).is_ok()
    } else {
        true
    }
}

pub fn set_wallpaper(path: &Path) -> Result<()> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let path_str = path.to_string_lossy();

    let cmd = if desktop.contains("xfce") {
        format!(
            "xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitorVGA-1/workspace0/last-image -s \"{path_str}\""
        )
    } else if desktop.contains("gnome") {
        format!("gsettings set org.gnome.desktop.background picture-uri \"file://{path_str}\"")
    } else if desktop.contains("kde") {
        format!(
            "qdbus org.kde.plasmashell /PlasmaShell org.kde.PlasmaShell.evaluateScript 'var allDesktops = desktops();for (i=0;i<allDesktops.length;i++) {{d = allDesktops[i];d.wallpaperPlugin = \"org.kde.image\";d.currentConfigGroup = Array(\"Wallpaper\", \"org.kde.image\", \"General\");d.writeConfig(\"Image\", \"{path_str}\")}}'"
        )
    } else {
        tracing::warn!("不支持的桌面环境: {desktop}");
        return Ok(());
    };

    Command::new("/bin/sh").arg("-c").arg(cmd).status()?;
    Ok(())
}

pub fn prepare_tray_environment() {}

pub fn init_app_identity() {}

pub fn apply_app_icon_to_windows() {}

pub fn set_dock_visible(_visible: bool) {}

pub fn open_directory(path: &Path) {
    let _ = Command::new("xdg-open").arg(path).spawn();
}

pub fn reveal_file(path: &Path) {
    if let Some(parent) = path.parent() {
        open_directory(parent);
    }
}

static TRAY_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn init_tray_daemon() {}

pub fn run_tray_daemon<F, R>(mut on_tick: F, _on_reopen: R)
where
    F: FnMut(),
    R: FnMut(),
{
    use std::sync::atomic::Ordering;
    TRAY_RUNNING.store(true, Ordering::SeqCst);
    while TRAY_RUNNING.load(Ordering::SeqCst) {
        on_tick();
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
}

pub fn stop_tray_daemon() {
    TRAY_RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
}

pub fn activate_pid(_pid: u32) -> bool {
    false
}

fn xdg_config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
}
