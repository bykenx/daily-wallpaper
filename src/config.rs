use std::fs;
use std::path::PathBuf;

pub const PACKAGE_NAME: &str = "daily-wallpaper";
pub const CONFIG_FILE_NAME: &str = "config.yml";
pub const DB_FILE_NAME: &str = "app.db";

pub fn app_home() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(format!(".{PACKAGE_NAME}"))
}

pub fn config_file_path() -> PathBuf {
    app_home().join(CONFIG_FILE_NAME)
}

pub fn db_file_path() -> PathBuf {
    app_home().join(DB_FILE_NAME)
}

pub fn images_dir() -> PathBuf {
    app_home().join("images")
}

pub fn thumbnails_dir() -> PathBuf {
    app_home().join("thumbnails")
}

pub fn blur_dir() -> PathBuf {
    app_home().join("blur")
}

pub fn ensure_app_dirs() -> std::io::Result<()> {
    fs::create_dir_all(app_home())?;
    fs::create_dir_all(images_dir())?;
    fs::create_dir_all(thumbnails_dir())?;
    fs::create_dir_all(blur_dir())?;
    Ok(())
}
