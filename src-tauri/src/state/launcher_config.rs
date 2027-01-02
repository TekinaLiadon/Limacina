use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use crate::log_err;
use crate::state::dto::default_true;
use crate::utils::backup_corrupt_file;
use crate::utils::download_file::write_atomic_sync;
use crate::utils::env_info::path_from_mixed_separators;
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::ensure_parent_dir_sync;

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct SavedLogin {
    pub username: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct AuthProjectConfig {
    pub logins: Vec<SavedLogin>,
}

fn default_theme() -> String {
    "default-dark".to_string()
}

static RESOLVED_LAUNCHER_PATH: OnceLock<RwLock<PathBuf>> = OnceLock::new();

#[cfg(test)]
static TEST_CONFIG_FILE_PATH: OnceLock<RwLock<Option<PathBuf>>> = OnceLock::new();

#[cfg(test)]
fn test_config_file_path() -> Option<PathBuf> {
    TEST_CONFIG_FILE_PATH
        .get()
        .and_then(|lock| lock.read().ok())
        .and_then(|guard| guard.clone())
}

#[cfg(test)]
pub(crate) fn set_config_file_path_for_tests(path: Option<PathBuf>) -> Option<PathBuf> {
    let lock = TEST_CONFIG_FILE_PATH.get_or_init(|| RwLock::new(None));
    let mut guard = lock.write().unwrap_or_else(|e| e.into_inner());
    std::mem::replace(&mut *guard, path)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LauncherConfig {
    pub launcher_path: String,

    #[serde(default = "default_true")]
    pub discord_activity: bool,
    #[serde(default = "default_true")]
    pub keep_old_configs: bool,
    #[serde(default)]
    pub download_speed_limit: Option<u64>,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default = "default_true")]
    pub system_notifications: bool,
    #[serde(default)]
    pub debug_mode: bool,
    #[serde(default)]
    pub start_with_system: bool,
    #[serde(default)]
    pub close_after_launch: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,

    #[serde(default = "default_theme")]
    pub theme: String,

    #[serde(default = "default_true")]
    pub animations_enabled: bool,

    #[serde(default)]
    pub project_names: Vec<String>,

    #[serde(default)]
    pub current_project: Option<String>,

    #[serde(default)]
    pub projects: HashMap<String, AuthProjectConfig>,

    #[serde(default)]
    pub install_id: Option<String>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            launcher_path: String::new(),
            discord_activity: true,
            keep_old_configs: true,
            download_speed_limit: None,
            auto_update: true,
            system_notifications: true,
            debug_mode: false,
            start_with_system: false,
            close_after_launch: false,
            minimize_to_tray: false,
            theme: default_theme(),
            animations_enabled: true,
            project_names: Vec::new(),
            current_project: None,
            projects: HashMap::new(),
            install_id: None,
        }
    }
}

impl LauncherConfig {
    fn config_file_path() -> Result<std::path::PathBuf> {
        #[cfg(test)]
        {
            test_config_file_path().ok_or_else(|| {
                anyhow::anyhow!("Тестовый путь конфига не задан: используйте ConfigFileGuard")
            })
        }
        #[cfg(not(test))]
        {
            Ok(Self::config_dir()?.join("config.json"))
        }
    }

    pub(crate) fn config_dir() -> Result<std::path::PathBuf> {
        let config_dir = dirs::config_dir().ok_or_else(|| {
            anyhow::Error::new(LauncherError::DiskIo(
                "Не удалось определить директорию конфигурации".to_string(),
            ))
        })?;
        let launcher_name = crate::utils::env_info::get_launcher_name();
        Ok(config_dir.join(launcher_name))
    }

    fn fallback_path() -> PathBuf {
        crate::utils::env_info::get_home_dir()
            .map(|h| h.join(crate::utils::env_info::get_launcher_name()))
            .unwrap_or_default()
    }

    fn resolve_uncached() -> Result<PathBuf> {
        Ok(Self::load()?
            .filter(|c| !c.launcher_path.trim().is_empty())
            .map(|c| path_from_mixed_separators(&c.launcher_path))
            .unwrap_or_else(Self::fallback_path))
    }

    pub fn resolved_launcher_path() -> PathBuf {
        if let Some(cache) = RESOLVED_LAUNCHER_PATH.get() {
            return cache.read().unwrap_or_else(|e| e.into_inner()).clone();
        }
        match Self::resolve_uncached() {
            Ok(path) => {
                let _ = RESOLVED_LAUNCHER_PATH.set(RwLock::new(path.clone()));
                path
            }
            Err(e) => {
                log_err!(
                    "Не удалось прочитать конфиг лаунчера для определения пути данных: {e:#}, временно используем резервный путь"
                );
                Self::fallback_path()
            }
        }
    }

    fn update_resolved_path(&self) {
        if self.launcher_path.trim().is_empty() {
            return;
        }
        if let Some(cache) = RESOLVED_LAUNCHER_PATH.get() {
            if let Ok(mut guard) = cache.write() {
                *guard = path_from_mixed_separators(&self.launcher_path);
            }
        }
    }

    pub fn load() -> Result<Option<Self>> {
        let path = Self::config_file_path()?;
        if !path.exists() {
            return Ok(None);
        }

        let content = fs::read_to_string(&path)
            .with_context(|| format!("Не удалось прочитать {:?}", path))?;
        match serde_json::from_str::<LauncherConfig>(&content) {
            Ok(config) => Ok(Some(config)),
            Err(e) => {
                let _ = backup_corrupt_file(&path, "json.bak", &anyhow::Error::from(e));
                Ok(None)
            }
        }
    }

    pub(crate) fn serialize_for_save(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| {
            anyhow::Error::new(LauncherError::DiskIo(format!(
                "Не удалось сериализовать конфиг: {}",
                e
            )))
        })
    }

    pub(crate) fn write_serialized(path: &Path, content: &str) -> Result<()> {
        ensure_parent_dir_sync(path)?;
        write_atomic_sync(path, content.as_bytes())
    }

    fn data_path_to_remember(&self) -> PathBuf {
        if self.launcher_path.trim().is_empty() {
            Self::fallback_path()
        } else {
            path_from_mixed_separators(&self.launcher_path)
        }
    }

    pub(crate) fn on_saved_update_path(&self) {
        self.update_resolved_path();
        crate::utils::winreg::remember_data_path(&self.data_path_to_remember());
    }

    #[cfg(test)]
    pub(crate) fn override_resolved_launcher_path_for_tests(path: &Path) {
        let cache = RESOLVED_LAUNCHER_PATH.get_or_init(|| RwLock::new(path.to_path_buf()));
        *cache.write().unwrap_or_else(|e| e.into_inner()) = path.to_path_buf();
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_file_path()?;
        let content = self.serialize_for_save()?;
        Self::write_serialized(&path, &content)?;
        self.on_saved_update_path();
        Ok(())
    }

    #[cfg(any(test, all(target_os = "windows", not(debug_assertions))))]
    pub(crate) fn seed_from_install_dir(install_dir: &Path) -> Result<Self> {
        let mut config = Self::default();
        config.apply_default_project();
        config.launcher_path = install_dir.to_string_lossy().to_string();
        crate::init::InitPaths::from_base(install_dir.to_path_buf()).create_base_dirs()?;
        config.save()?;
        Ok(config)
    }

    pub fn add_login(&mut self, project: &str, username: &str) {
        let project_config = self.projects.entry(project.to_string()).or_default();
        project_config.logins.retain(|l| l.username != username);
        project_config.logins.insert(
            0,
            SavedLogin {
                username: username.to_string(),
            },
        );
    }

    pub fn remove_login(&mut self, project: &str, username: &str) {
        if let Some(project_config) = self.projects.get_mut(project) {
            project_config.logins.retain(|l| l.username != username);
            if project_config.logins.is_empty() {
                self.projects.remove(project);
            }
        }
    }

    pub fn get_logins(&self, project: &str) -> Vec<String> {
        self.projects
            .get(project)
            .map(|p| p.logins.iter().map(|l| l.username.clone()).collect())
            .unwrap_or_default()
    }

    pub fn has_project(&self, project: &str) -> bool {
        self.project_names.iter().any(|p| p == project)
    }

    pub fn add_project(&mut self, project: &str) {
        if !self.has_project(project) {
            self.project_names.push(project.to_string());
        }
        self.current_project = Some(project.to_string());
    }

    pub fn remove_project(&mut self, project: &str) {
        self.project_names.retain(|p| p != project);
        self.projects.remove(project);
        if self.current_project.as_deref() == Some(project) {
            self.current_project = self.project_names.first().cloned();
        }
    }

    pub fn normalize_current_project(&mut self) -> bool {
        let valid = self
            .current_project
            .as_deref()
            .is_some_and(|name| self.project_names.iter().any(|project| project == name));
        if valid {
            return false;
        }
        let next = self.project_names.first().cloned();
        let changed = self.current_project != next;
        self.current_project = next;
        changed
    }

    pub fn apply_default_project(&mut self) -> bool {
        if !self.project_names.is_empty() || crate::utils::env_info::is_offline_build() {
            return false;
        }
        let default_project = crate::utils::env_info::get_default_project_name();
        if default_project.is_empty() {
            return false;
        }
        self.project_names = vec![default_project.clone()];
        if self.current_project.is_none() {
            self.current_project = Some(default_project);
        }
        true
    }
}

#[cfg(all(target_os = "windows", not(debug_assertions)))]
pub(crate) fn try_seed_from_installed_exe() -> Option<LauncherConfig> {
    let Some(exe_dir) = crate::utils::env_info::exe_dir() else {
        log_err!("Не удалось определить папку установки для создания конфига");
        return None;
    };
    match LauncherConfig::seed_from_install_dir(&exe_dir) {
        Ok(config) => Some(config),
        Err(e) => {
            log_err!("Не удалось создать конфиг из папки установки: {e:#}");
            None
        }
    }
}

#[cfg(not(all(target_os = "windows", not(debug_assertions))))]
pub(crate) fn try_seed_from_installed_exe() -> Option<LauncherConfig> {
    None
}

#[cfg(test)]
mod tests;
