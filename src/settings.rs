use crate::config;
use crate::source::types::WallpaperSource;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    #[serde(default)]
    pub current_source: WallpaperSource,
    #[serde(default)]
    pub current_image: String,
    #[serde(default)]
    pub auto_update: bool,
    #[serde(default)]
    pub time_to_update: String,
    #[serde(default)]
    pub auto_run_at_system_boot: bool,
    #[serde(default)]
    pub quality_first: bool,
    #[serde(default)]
    pub last_auto_update_date: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            current_source: WallpaperSource::Bing,
            current_image: String::new(),
            auto_update: false,
            time_to_update: "09:00:00".to_string(),
            auto_run_at_system_boot: false,
            quality_first: false,
            last_auto_update_date: String::new(),
        }
    }
}

#[derive(Clone)]
pub struct SettingsStore {
    path: PathBuf,
    write_lock: Arc<Mutex<()>>,
    tx: Arc<watch::Sender<Settings>>,
}

impl SettingsStore {
    pub fn init_default() -> Result<Self> {
        config::ensure_app_dirs()?;
        Self::init_at(config::config_file_path())
    }

    pub fn init_at(path: PathBuf) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let settings = if path.is_file() {
            let content = fs::read_to_string(&path)?;
            serde_yaml::from_str::<Settings>(&content).unwrap_or_default()
        } else {
            let defaults = Settings::default();
            write_yaml_file(&path, &defaults)?;
            defaults
        };

        let (tx, _) = watch::channel(settings);
        Ok(Self {
            path,
            write_lock: Arc::new(Mutex::new(())),
            tx: Arc::new(tx),
        })
    }

    pub fn get(&self) -> Settings {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<Settings> {
        self.tx.subscribe()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn update(&self, mutate: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let _guard = self.write_lock.lock().expect("settings lock poisoned");
        let current = self.tx.borrow().clone();
        let mut next = current.clone();
        mutate(&mut next);
        if next != current {
            write_yaml_file(&self.path, &next)?;
            self.tx.send_replace(next.clone());
        }
        Ok(next)
    }

    pub fn reload_from_disk(&self) -> Result<bool> {
        let _guard = self.write_lock.lock().expect("settings lock poisoned");
        if !self.path.is_file() {
            return Ok(false);
        }
        let content = fs::read_to_string(&self.path)?;
        let disk_settings: Settings = serde_yaml::from_str(&content)?;
        if disk_settings != *self.tx.borrow() {
            self.tx.send_replace(disk_settings);
            return Ok(true);
        }
        Ok(false)
    }
}

fn write_yaml_file(path: &Path, settings: &Settings) -> Result<()> {
    let yaml = serde_yaml::to_string(settings)?;
    let tmp_name = format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("config"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    fs::write(&tmp_path, yaml)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_compatibility_with_go_version() {
        let go_yaml = r#"
current_source: bing
current_image: https://cn.bing.com/th?id=OHR.Test.jpg
auto_update: true
time_to_update: "08:30:00"
auto_run_at_system_boot: true
quality_first: false
last_auto_update_date: "2026-12-27"
"#;
        let parsed: Settings = serde_yaml::from_str(go_yaml).unwrap();
        assert_eq!(parsed.current_source, WallpaperSource::Bing);
        assert!(parsed.auto_update);
        assert_eq!(parsed.time_to_update, "08:30:00");
        assert!(parsed.auto_run_at_system_boot);
        assert!(!parsed.quality_first);
        assert_eq!(parsed.last_auto_update_date, "2026-12-27");

        // Empty or unknown source falls back to Bing
        let empty_src: Settings = serde_yaml::from_str("current_source: \"\"\n").unwrap();
        assert_eq!(empty_src.current_source, WallpaperSource::Bing);
    }

    #[test]
    fn update_persists_and_notifies_watchers() {
        let tmp = std::env::temp_dir().join(format!(
            "daily_wallpaper_settings_test_{}.yml",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);

        let store = SettingsStore::init_at(tmp.clone()).unwrap();
        let mut rx = store.subscribe();

        let updated = store
            .update(|s| {
                s.auto_update = true;
                s.quality_first = true;
            })
            .unwrap();

        assert!(updated.auto_update);
        assert!(updated.quality_first);
        assert!(rx.has_changed().unwrap());
        assert_eq!(*rx.borrow_and_update(), updated);

        let reloaded = SettingsStore::init_at(tmp.clone()).unwrap().get();
        assert!(reloaded.auto_update);
        assert!(reloaded.quality_first);

        let _ = fs::remove_file(&tmp);
    }
}
