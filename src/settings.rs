use crate::config;
use anyhow::Result;
use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    #[serde(default)]
    pub current_source: String,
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
            current_source: "bing".to_string(),
            current_image: String::new(),
            auto_update: false,
            time_to_update: "09:00:00".to_string(),
            auto_run_at_system_boot: false,
            quality_first: false,
            last_auto_update_date: String::new(),
        }
    }
}

impl Settings {
    pub fn effective_source(&self) -> &str {
        if self.current_source.trim().is_empty() {
            "bing"
        } else {
            self.current_source.as_str()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SettingsPatch {
    pub current_source: Option<String>,
    pub current_image: Option<String>,
    pub auto_update: Option<bool>,
    pub time_to_update: Option<String>,
    pub auto_run_at_system_boot: Option<bool>,
    pub quality_first: Option<bool>,
    pub last_auto_update_date: Option<String>,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct FieldChanged: u32 {
        const CURRENT_SOURCE          = 1 << 0;
        const CURRENT_IMAGE           = 1 << 1;
        const AUTO_UPDATE             = 1 << 2;
        const TIME_TO_UPDATE          = 1 << 3;
        const AUTO_RUN_AT_SYSTEM_BOOT = 1 << 4;
        const QUALITY_FIRST           = 1 << 5;
        const LAST_AUTO_UPDATE_DATE   = 1 << 6;
    }
}

#[derive(Debug, Clone)]
pub struct SettingsEvent {
    pub settings: Settings,
    pub changed: FieldChanged,
    pub image_already_applied: bool,
    pub from_disk_reload: bool,
}

#[derive(Clone)]
pub struct SettingsStore {
    path: PathBuf,
    inner: Arc<RwLock<Settings>>,
    tx: broadcast::Sender<SettingsEvent>,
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

        let (tx, _) = broadcast::channel(64);
        Ok(Self {
            path,
            inner: Arc::new(RwLock::new(settings)),
            tx,
        })
    }

    pub fn get(&self) -> Settings {
        self.inner.read().expect("settings lock poisoned").clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SettingsEvent> {
        self.tx.subscribe()
    }

    pub fn update(&self, patch: SettingsPatch) -> Result<(Settings, FieldChanged)> {
        self.update_inner(patch, false)
    }

    pub fn update_with_applied_image(&self, patch: SettingsPatch) -> Result<(Settings, FieldChanged)> {
        self.update_inner(patch, true)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn reload_from_disk(&self) -> Result<(Settings, FieldChanged)> {
        if !self.path.is_file() {
            return Ok((self.get(), FieldChanged::empty()));
        }
        let content = fs::read_to_string(&self.path)?;
        let disk_settings: Settings = serde_yaml::from_str(&content)?;

        let (updated, changed) = {
            let mut guard = self.inner.write().expect("settings lock poisoned");
            let changed = diff_settings(&guard, &disk_settings);
            if !changed.is_empty() {
                *guard = disk_settings;
            }
            (guard.clone(), changed)
        };

        if !changed.is_empty() {
            let _ = self.tx.send(SettingsEvent {
                settings: updated.clone(),
                changed,
                image_already_applied: true,
                from_disk_reload: true,
            });
        }

        Ok((updated, changed))
    }

    fn update_inner(
        &self,
        patch: SettingsPatch,
        image_already_applied: bool,
    ) -> Result<(Settings, FieldChanged)> {
        let (updated, changed) = {
            let mut guard = self.inner.write().expect("settings lock poisoned");
            let changed = merge_settings(&mut guard, patch);
            let snapshot = guard.clone();
            if !changed.is_empty() {
                write_yaml_file(&self.path, &snapshot)?;
            }
            (snapshot, changed)
        };

        if !changed.is_empty() {
            let _ = self.tx.send(SettingsEvent {
                settings: updated.clone(),
                changed,
                image_already_applied,
                from_disk_reload: false,
            });
        }

        Ok((updated, changed))
    }
}

fn diff_settings(old: &Settings, new: &Settings) -> FieldChanged {
    let mut changed = FieldChanged::empty();
    if old.current_source != new.current_source {
        changed |= FieldChanged::CURRENT_SOURCE;
    }
    if old.current_image != new.current_image {
        changed |= FieldChanged::CURRENT_IMAGE;
    }
    if old.auto_update != new.auto_update {
        changed |= FieldChanged::AUTO_UPDATE;
    }
    if old.time_to_update != new.time_to_update {
        changed |= FieldChanged::TIME_TO_UPDATE;
    }
    if old.auto_run_at_system_boot != new.auto_run_at_system_boot {
        changed |= FieldChanged::AUTO_RUN_AT_SYSTEM_BOOT;
    }
    if old.quality_first != new.quality_first {
        changed |= FieldChanged::QUALITY_FIRST;
    }
    if old.last_auto_update_date != new.last_auto_update_date {
        changed |= FieldChanged::LAST_AUTO_UPDATE_DATE;
    }
    changed
}

fn merge_settings(dst: &mut Settings, patch: SettingsPatch) -> FieldChanged {
    let mut changed = FieldChanged::empty();

    if let Some(v) = patch.current_source {
        if dst.current_source != v {
            dst.current_source = v;
            changed |= FieldChanged::CURRENT_SOURCE;
        }
    }
    if let Some(v) = patch.current_image {
        if dst.current_image != v {
            dst.current_image = v;
            changed |= FieldChanged::CURRENT_IMAGE;
        }
    }
    if let Some(v) = patch.auto_update {
        if dst.auto_update != v {
            dst.auto_update = v;
            changed |= FieldChanged::AUTO_UPDATE;
        }
    }
    if let Some(v) = patch.time_to_update {
        if dst.time_to_update != v {
            dst.time_to_update = v;
            changed |= FieldChanged::TIME_TO_UPDATE;
        }
    }
    if let Some(v) = patch.auto_run_at_system_boot {
        if dst.auto_run_at_system_boot != v {
            dst.auto_run_at_system_boot = v;
            changed |= FieldChanged::AUTO_RUN_AT_SYSTEM_BOOT;
        }
    }
    if let Some(v) = patch.quality_first {
        if dst.quality_first != v {
            dst.quality_first = v;
            changed |= FieldChanged::QUALITY_FIRST;
        }
    }
    if let Some(v) = patch.last_auto_update_date {
        if dst.last_auto_update_date != v {
            dst.last_auto_update_date = v;
            changed |= FieldChanged::LAST_AUTO_UPDATE_DATE;
        }
    }

    changed
}

fn write_yaml_file(path: &Path, settings: &Settings) -> Result<()> {
    let yaml = serde_yaml::to_string(settings)?;
    fs::write(path, yaml)?;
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
        assert_eq!(parsed.current_source, "bing");
        assert!(parsed.auto_update);
        assert_eq!(parsed.time_to_update, "08:30:00");
        assert!(parsed.auto_run_at_system_boot);
        assert!(!parsed.quality_first);
        assert_eq!(parsed.last_auto_update_date, "2026-12-27");
    }

    #[test]
    fn patch_updates_only_changed_fields() {
        let tmp = std::env::temp_dir().join(format!(
            "daily_wallpaper_settings_test_{}.yml",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);

        let store = SettingsStore::init_at(tmp.clone()).unwrap();
        let (_, changed) = store
            .update(SettingsPatch {
                auto_update: Some(true),
                quality_first: Some(true),
                ..Default::default()
            })
            .unwrap();

        assert!(changed.contains(FieldChanged::AUTO_UPDATE));
        assert!(changed.contains(FieldChanged::QUALITY_FIRST));
        assert!(!changed.contains(FieldChanged::CURRENT_SOURCE));

        let reloaded = SettingsStore::init_at(tmp.clone()).unwrap().get();
        assert!(reloaded.auto_update);
        assert!(reloaded.quality_first);

        let _ = fs::remove_file(&tmp);
    }
}
