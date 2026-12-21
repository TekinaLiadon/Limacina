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
use crate::utils::errors::LauncherError;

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
pub(crate) fn set_config_file_path_for_tests(path: Option<PathBuf>) {
    let lock = TEST_CONFIG_FILE_PATH.get_or_init(|| RwLock::new(None));
    *lock.write().unwrap_or_else(|e| e.into_inner()) = path;
}

fn normalize_path(raw: &str) -> PathBuf {
    PathBuf::from(raw.replace('/', std::path::MAIN_SEPARATOR_STR))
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
        if let Some(path) = test_config_file_path() {
            return Ok(path);
        }
        Ok(Self::config_dir()?.join("config.json"))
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
            .map(|c| normalize_path(&c.launcher_path))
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
                *guard = normalize_path(&self.launcher_path);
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
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Не удалось создать каталог {parent:?}"))?;
        }
        write_atomic_sync(path, content.as_bytes())
    }

    fn data_path_to_remember(&self) -> PathBuf {
        if self.launcher_path.trim().is_empty() {
            Self::fallback_path()
        } else {
            normalize_path(&self.launcher_path)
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
        for dir in ["project", "manifest", "java"] {
            let path = install_dir.join(dir);
            fs::create_dir_all(&path).map_err(|e| {
                anyhow::Error::new(LauncherError::DiskIo(format!(
                    "Не удалось создать папку \"{}\": {}",
                    path.display(),
                    e
                )))
            })?;
        }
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
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()));
    let Some(exe_dir) = exe_dir else {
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
mod tests {
    use super::*;
    use crate::test_support::{ConfigFileGuard, LauncherDirGuard};

    #[test]
    fn config_dir_is_named_after_launcher() {
        let dir = LauncherConfig::config_dir().expect("папка настроек");

        assert_eq!(
            dir.file_name(),
            Some(std::ffi::OsStr::new(
                &crate::utils::env_info::get_launcher_name()
            ))
        );
    }

    #[tokio::test]
    async fn resolve_errors_when_config_unreadable() {
        let dir = LauncherDirGuard::acquire("resolve_unreadable").await;
        let blocked = dir.root().join("config_dir");
        std::fs::create_dir_all(&blocked).expect("каталог вместо файла конфига");
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config_dir");

        assert!(
            LauncherConfig::resolve_uncached().is_err(),
            "ошибка чтения конфига должна возвращаться наружу, а не глотаться"
        );
    }

    #[tokio::test]
    async fn resolve_uses_configured_launcher_path() {
        let dir = LauncherDirGuard::acquire("resolve_configured").await;
        std::fs::write(
            dir.root().join("config.json"),
            r#"{ "launcherPath": "C:/Games/Limacina" }"#,
        )
        .expect("запись конфига");
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");

        let path = LauncherConfig::resolve_uncached().expect("путь из конфига");

        assert_eq!(path, normalize_path("C:/Games/Limacina"));
    }

    #[tokio::test]
    async fn resolve_falls_back_without_config() {
        let dir = LauncherDirGuard::acquire("resolve_fallback").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "missing.json");

        let path = LauncherConfig::resolve_uncached().expect("резервный путь");

        assert_eq!(path, LauncherConfig::fallback_path());
    }

    #[test]
    fn current_project_survives_json_round_trip() {
        let mut config = LauncherConfig {
            launcher_path: "/home/user/Limacina".to_string(),
            ..Default::default()
        };
        config.add_login("Cordelia", "player");
        config.add_project("Cordelia");
        config.add_project("Sandbox");

        let json = serde_json::to_string(&config).expect("сериализация в JSON");
        let parsed: LauncherConfig = serde_json::from_str(&json).expect("разбор JSON");

        assert_eq!(parsed.project_names, vec!["Cordelia", "Sandbox"]);
        assert_eq!(parsed.current_project.as_deref(), Some("Sandbox"));
        assert_eq!(parsed.get_logins("Cordelia"), vec!["player".to_string()]);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&json).unwrap()["projects"]["Cordelia"]
                ["logins"][0]["username"],
            "player"
        );
    }

    #[test]
    fn old_config_without_current_project_parses() {
        let json = r#"{ "launcherPath": "/home/user/Limacina", "projectNames": ["Cordelia"] }"#;
        let parsed: LauncherConfig = serde_json::from_str(json).expect("разбор старого JSON");

        assert_eq!(parsed.current_project, None);
        assert!(parsed.has_project("Cordelia"));
        assert!(parsed.auto_update);
    }

    #[test]
    fn old_config_without_install_id_parses_as_none() {
        let json = r#"{ "launcherPath": "/home/user/Limacina", "projectNames": ["Cordelia"] }"#;
        let parsed: LauncherConfig = serde_json::from_str(json).expect("разбор старого JSON");

        assert_eq!(parsed.install_id, None);
    }

    #[test]
    fn install_id_round_trips_as_camel_case_key() {
        let mut config = LauncherConfig {
            launcher_path: "/home/user/Limacina".to_string(),
            ..Default::default()
        };
        config.install_id = Some("v1-0123456789abcdef0123456789abcdef".to_string());

        let json = serde_json::to_string(&config).expect("сериализация в JSON");
        let raw = serde_json::from_str::<serde_json::Value>(&json).unwrap();
        assert_eq!(
            raw["installId"].as_str(),
            Some("v1-0123456789abcdef0123456789abcdef")
        );

        let parsed: LauncherConfig = serde_json::from_str(&json).expect("повторный разбор");
        assert_eq!(
            parsed.install_id.as_deref(),
            Some("v1-0123456789abcdef0123456789abcdef")
        );
    }

    #[test]
    fn normalize_current_project_prefers_saved_then_first() {
        let mut config = LauncherConfig {
            project_names: vec!["Alpha".to_string(), "Beta".to_string()],
            ..Default::default()
        };
        assert!(config.normalize_current_project());
        assert_eq!(config.current_project.as_deref(), Some("Alpha"));
        assert!(!config.normalize_current_project());

        config.current_project = Some("Beta".to_string());
        assert!(!config.normalize_current_project());
        assert_eq!(config.current_project.as_deref(), Some("Beta"));

        config.current_project = Some("Removed".to_string());
        assert!(config.normalize_current_project());
        assert_eq!(config.current_project.as_deref(), Some("Alpha"));

        config.project_names.clear();
        config.current_project = Some("Alpha".to_string());
        assert!(config.normalize_current_project());
        assert_eq!(config.current_project, None);
    }

    #[test]
    fn add_project_is_idempotent() {
        let mut config = LauncherConfig::default();
        config.add_project("Cordelia");
        config.add_project("Cordelia");

        assert_eq!(config.project_names, vec!["Cordelia"]);
    }

    #[test]
    fn remove_project_switches_current_and_drops_logins() {
        let mut config = LauncherConfig::default();
        config.add_project("Cordelia");
        config.add_login("Cordelia", "player");
        config.add_project("Sandbox");
        config.add_login("Sandbox", "builder");

        config.remove_project("Sandbox");

        assert_eq!(config.project_names, vec!["Cordelia"]);
        assert_eq!(config.current_project.as_deref(), Some("Cordelia"));
        assert!(config.get_logins("Sandbox").is_empty());
        assert_eq!(config.get_logins("Cordelia"), vec!["player".to_string()]);
    }

    #[test]
    fn remove_project_keeps_current_when_other_project_removed() {
        let mut config = LauncherConfig::default();
        config.add_project("Cordelia");
        config.add_project("Sandbox");

        config.remove_project("Cordelia");

        assert_eq!(config.project_names, vec!["Sandbox"]);
        assert_eq!(config.current_project.as_deref(), Some("Sandbox"));
    }

    #[test]
    fn remove_last_project_clears_current() {
        let mut config = LauncherConfig::default();
        config.add_project("Cordelia");
        config.add_login("Cordelia", "player");

        config.remove_project("Cordelia");

        assert!(config.project_names.is_empty());
        assert_eq!(config.current_project, None);
        assert!(config.get_logins("Cordelia").is_empty());
    }

    #[tokio::test]
    async fn load_moves_corrupt_config_to_backup_and_falls_back_to_none() {
        let dir = LauncherDirGuard::acquire("corrupt_config").await;
        let path = dir.root().join("config.json");
        fs::write(&path, "not valid json").expect("запись битого конфига");
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");

        let loaded = LauncherConfig::load().expect("битый конфиг не должен ломать загрузку");

        assert!(
            loaded.is_none(),
            "после бэкапа конфиг считается отсутствующим"
        );
        assert!(!path.exists(), "битый конфиг должен быть убран с пути");
        assert!(
            dir.root().join("config.json.bak").exists(),
            "битый конфиг должен быть сохранён в бэкап"
        );
    }

    struct ProjectNameEnvGuard {
        original: Option<String>,
    }

    impl ProjectNameEnvGuard {
        fn acquire() -> Self {
            let original = std::env::var("LAUNCHER_PROJECT_NAME").ok();
            std::env::remove_var("LAUNCHER_PROJECT_NAME");
            Self { original }
        }
    }

    impl Drop for ProjectNameEnvGuard {
        fn drop(&mut self) {
            match &self.original {
                Some(value) => std::env::set_var("LAUNCHER_PROJECT_NAME", value),
                None => std::env::remove_var("LAUNCHER_PROJECT_NAME"),
            }
        }
    }

    #[test]
    fn apply_default_project_follows_env_and_existing_state() {
        let _guard = ProjectNameEnvGuard::acquire();

        let mut config = LauncherConfig::default();
        assert!(!config.apply_default_project());
        assert!(config.project_names.is_empty());

        std::env::set_var("LAUNCHER_PROJECT_NAME", "Avelmor");
        assert!(config.apply_default_project());
        assert_eq!(config.project_names, vec!["Avelmor"]);
        assert_eq!(config.current_project.as_deref(), Some("Avelmor"));

        assert!(
            !config.apply_default_project(),
            "повторный вызов без эффекта"
        );
        assert_eq!(config.project_names.len(), 1);

        let mut kept = LauncherConfig::default();
        kept.add_project("Her");
        kept.current_project = None;
        assert!(!kept.apply_default_project());
        assert_eq!(kept.project_names, vec!["Her"]);
        assert!(kept.current_project.is_none());
    }

    #[tokio::test]
    async fn seed_from_install_dir_creates_dirs_and_persists_config() {
        let dir = LauncherDirGuard::acquire("seed_install_dir").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let install = dir.root().join("install");

        let config =
            LauncherConfig::seed_from_install_dir(&install).expect("конфиг из папки установки");

        assert_eq!(PathBuf::from(&config.launcher_path), install);
        for sub in ["project", "manifest", "java"] {
            assert!(
                install.join(sub).is_dir(),
                "папка {sub} должна быть создана"
            );
        }
        let saved = LauncherConfig::load()
            .expect("чтение конфига")
            .expect("конфиг должен быть записан");
        assert_eq!(saved.launcher_path, config.launcher_path);
    }

    #[tokio::test]
    async fn seed_from_install_dir_fails_before_config_write() {
        let dir = LauncherDirGuard::acquire("seed_install_dir_fail").await;
        let _config_guard = ConfigFileGuard::acquire(dir.root(), "config.json");
        let blocked = dir.root().join("blocked");
        std::fs::write(&blocked, b"not a directory").expect("файл-заглушка вместо папки");

        let error = LauncherConfig::seed_from_install_dir(&blocked)
            .expect_err("создание папок под файлом-заглушкой должно падать");

        assert!(
            error.to_string().contains("os error"),
            "ожидается ошибка создания папок, получено: {error}"
        );
        assert!(
            !dir.root().join("config.json").exists(),
            "конфиг не должен записываться при неудачном создании папок"
        );
    }

    #[test]
    fn behavior_flags_default_to_disabled() {
        let json = r#"{ "launcherPath": "/home/user/Limacina" }"#;
        let parsed: LauncherConfig = serde_json::from_str(json).expect("разбор JSON");

        assert!(!parsed.debug_mode);
        assert!(!parsed.start_with_system);
        assert!(!parsed.close_after_launch);
        assert!(!parsed.minimize_to_tray);
        assert!(parsed.keep_old_configs);
    }
}
