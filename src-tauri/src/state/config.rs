use crate::launcher_server::fetch_project_config;
use crate::log_err;
use crate::state::dto::GlobalState;
use crate::state::launcher_config::LauncherConfig;
use crate::utils::backup_corrupt_file;
use crate::utils::download_file::write_atomic;
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::ensure_parent_dir_with;
use crate::{
    state::dto::ProjectConfig,
    utils::env_info::{
        default_server_url, is_valid_folder_name, launcher_path, normalize_server_url,
    },
};
use anyhow::{Context, Result};
use tokio::fs::{read_to_string, remove_file};
use tokio::sync::{Mutex, MutexGuard};
use toml::{from_str, to_string_pretty};

static PROJECT_CONFIG_WRITE_LOCK: Mutex<()> = Mutex::const_new(());

pub(crate) async fn project_config_write_lock() -> MutexGuard<'static, ()> {
    PROJECT_CONFIG_WRITE_LOCK.lock().await
}

pub(crate) fn ensure_project_selected(project_name: &str) -> Result<()> {
    if project_name.trim().is_empty() {
        return Err(LauncherError::ProjectNotSelected.into());
    }
    Ok(())
}

pub(crate) async fn current_project_config(state: &Mutex<GlobalState>) -> Result<ProjectConfig> {
    let config = state.lock().await.project_config.clone();
    ensure_project_selected(&config.project_name)?;
    Ok(config)
}

pub fn validate_project_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(LauncherError::ProjectNameEmpty.into());
    }
    if trimmed.chars().count() > 64 {
        return Err(LauncherError::ProjectNameTooLong.into());
    }
    if trimmed.contains('.') || !is_valid_folder_name(trimmed) {
        return Err(LauncherError::ProjectNameInvalidChars.into());
    }
    if trimmed.eq_ignore_ascii_case("config") {
        return Err(LauncherError::ProjectNameReserved.into());
    }
    Ok(())
}

pub fn validated_project_name(name: &str) -> Result<&str> {
    let trimmed = name.trim();
    validate_project_name(trimmed)?;
    Ok(trimmed)
}

impl ProjectConfig {
    pub(crate) async fn save_config(&self) -> Result<()> {
        let toml_string =
            to_string_pretty(self).context("Не удалось сериализовать конфиг профиля")?;
        let path = config_file_path(&self.project_name)?;
        ensure_parent_dir_with(&path, "каталог конфигов").await?;
        write_atomic(&path, toml_string.as_bytes())
            .await
            .with_context(|| {
                format!("Не удалось записать конфиг профиля {:?}", self.project_name)
            })?;
        Ok(())
    }
}

pub(crate) async fn update_project_config(
    state: &Mutex<GlobalState>,
    mutate: impl AsyncFnOnce(&mut ProjectConfig) -> Result<()>,
) -> Result<ProjectConfig> {
    let _write_guard = PROJECT_CONFIG_WRITE_LOCK.lock().await;
    let mut project_config = {
        let guard = state.lock().await;
        guard.project_config.clone()
    };
    mutate(&mut project_config).await?;
    project_config.save_config().await?;
    {
        let mut guard = state.lock().await;
        guard.project_config = project_config.clone();
    }
    Ok(project_config)
}

pub(crate) async fn set_project_config(
    state: &Mutex<GlobalState>,
    config: ProjectConfig,
) -> Result<()> {
    let _write_guard = PROJECT_CONFIG_WRITE_LOCK.lock().await;
    let mut guard = state.lock().await;
    guard.project_config = config;
    Ok(())
}

pub async fn load_config(project_name: &str) -> Result<ProjectConfig> {
    let path = config_file_path(project_name)?;
    let content = read_to_string(&path).await?;
    let config: ProjectConfig =
        from_str(&content).with_context(|| format!("Повреждён конфиг профиля {:?}", path))?;
    Ok(config)
}

pub async fn load_config_or_default(project_name: &str) -> Result<ProjectConfig> {
    match load_config(project_name).await {
        Ok(config) => Ok(config),
        Err(e) if is_missing_config(&e) => refetch_project_config(project_name, None).await,
        Err(e) if is_corrupt_config(&e) => recover_corrupt_config(project_name, &e).await,
        Err(e) => Err(e),
    }
}

fn default_project_config(project_name: &str) -> ProjectConfig {
    ProjectConfig {
        project_name: project_name.to_string(),
        ..ProjectConfig::default()
    }
}

fn config_file_path(project_name: &str) -> Result<std::path::PathBuf> {
    validate_project_name(project_name)?;
    Ok(launcher_path(Some("config"))?.join(format!("{}.toml", project_name)))
}

pub(crate) fn is_missing_config(e: &anyhow::Error) -> bool {
    e.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound)
    })
}

pub(crate) fn is_corrupt_config(e: &anyhow::Error) -> bool {
    e.chain().any(|cause| cause.is::<toml::de::Error>())
}

fn missing_server_url_error(project_name: &str) -> anyhow::Error {
    anyhow::anyhow!("У проекта {project_name} отсутствует server_url для восстановления")
}

async fn refetch_project_config(
    project_name: &str,
    server_url: Option<&str>,
) -> Result<ProjectConfig> {
    let Some(server_url) = server_url.map(str::to_string).or_else(default_server_url) else {
        return Ok(default_project_config(project_name));
    };
    let launcher_root = LauncherConfig::resolved_launcher_path()
        .to_string_lossy()
        .into_owned();
    crate::init::init_project_config(&launcher_root, project_name, Some(&server_url)).await
}

pub(crate) async fn in_memory_project_config(
    state: &Mutex<GlobalState>,
    project_name: &str,
) -> Option<ProjectConfig> {
    let guard = state.lock().await;
    (guard.project_config.project_name == project_name).then(|| guard.project_config.clone())
}

fn corrupt_config_online_flag(content: &str) -> Option<bool> {
    let mut flag = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        let Some((key, raw)) = trimmed.split_once('=') else {
            continue;
        };
        if key.trim() != "online" {
            continue;
        }
        match raw.trim() {
            "true" => flag = Some(true),
            "false" => flag = Some(false),
            _ => {}
        }
    }
    flag
}

async fn corrupt_online_flag(project_name: &str) -> Option<bool> {
    let path = config_file_path(project_name).ok()?;
    let content = read_to_string(&path).await.ok()?;
    corrupt_config_online_flag(&content)
}

async fn salvage_server_url_from_broken_toml(project_name: &str) -> Option<String> {
    let path = config_file_path(project_name).ok()?;
    let content = read_to_string(&path).await.ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("serverUrl") {
            continue;
        }
        let value = trimmed
            .split_once('=')
            .map(|(_, raw)| raw.trim())
            .unwrap_or_default();
        let value = value
            .strip_prefix('"')
            .and_then(|unquoted| unquoted.strip_suffix('"'))
            .or_else(|| {
                value
                    .strip_prefix('\'')
                    .and_then(|unquoted| unquoted.strip_suffix('\''))
            })
            .unwrap_or(value);
        if value.trim().is_empty() {
            continue;
        }
        return Some(normalize_server_url(value));
    }
    None
}

pub(crate) async fn recover_project_config(
    state: &Mutex<GlobalState>,
    project_name: &str,
    error: anyhow::Error,
) -> Result<ProjectConfig> {
    let corrupt = is_corrupt_config(&error);
    let salvaged = if corrupt {
        salvage_server_url_from_broken_toml(project_name).await
    } else {
        None
    };
    if corrupt {
        backup_corrupt_config(project_name, &error)?;
    }
    log_err!(
        "[config] Конфиг проекта {project_name} недоступен: {error:#}. Восстанавливаем конфиг из памяти или с сервера"
    );
    if let Some(config) = in_memory_project_config(state, project_name).await {
        return Ok(config);
    }
    let server_url = salvaged
        .or_else(default_server_url)
        .ok_or_else(|| missing_server_url_error(project_name))?;
    refetch_project_config(project_name, Some(&server_url)).await
}

async fn repair_empty_mc_version(config: ProjectConfig) -> Result<ProjectConfig> {
    if !config.online || !config.mc_version.trim().is_empty() {
        return Ok(config);
    }
    let server_url = config.resolved_server_url().ok_or_else(|| {
        anyhow::anyhow!(
            "У онлайн-проекта {} отсутствует server_url",
            config.project_name
        )
    })?;
    log_err!(
        "[config] В конфиге проекта {} пустая версия Minecraft, запрашиваем конфиг с сервера",
        config.project_name
    );
    let fetched = fetch_project_config(&server_url).await?;
    let toml_path = config_file_path(&config.project_name)?;
    remove_file(&toml_path).await.ok();
    let repaired = ProjectConfig {
        project_name: config.project_name.clone(),
        cpu_cores: config.cpu_cores,
        auto_join_server: config.auto_join_server,
        server_url: config.server_url.clone(),
        ..fetched
    };
    repaired.save_config().await?;
    Ok(repaired)
}

pub(crate) async fn load_repaired_project_config(
    state: &Mutex<GlobalState>,
    project_name: &str,
) -> Result<ProjectConfig> {
    let config = match load_config(project_name).await {
        Ok(config) => config,
        Err(e) if is_corrupt_config(&e) || is_missing_config(&e) => {
            recover_project_config(state, project_name, e).await?
        }
        Err(e) => {
            return Err(e).context(format!(
                "Не удалось прочитать конфиг проекта {project_name}"
            ))
        }
    };
    let config = repair_empty_mc_version(config).await?;
    update_project_config(state, async |stored: &mut ProjectConfig| {
        *stored = config;
        Ok(())
    })
    .await
}

pub(crate) fn backup_corrupt_config(project_name: &str, error: &anyhow::Error) -> Result<()> {
    backup_corrupt_file(&config_file_path(project_name)?, "toml.bak", error)
}

async fn recover_corrupt_config(
    project_name: &str,
    error: &anyhow::Error,
) -> Result<ProjectConfig> {
    let online = corrupt_online_flag(project_name).await.unwrap_or(true);
    let salvaged = salvage_server_url_from_broken_toml(project_name).await;
    backup_corrupt_config(project_name, error)?;
    if online && salvaged.is_none() {
        return Err(missing_server_url_error(project_name));
    }
    let recovered = ProjectConfig {
        online,
        server_url: salvaged,
        ..default_project_config(project_name)
    };
    log_err!("[config] Конфиг проекта {project_name} восстановлен дефолтом (online: {online})");
    recovered.save_config().await?;
    Ok(recovered)
}

#[cfg(test)]
use crate::test_support::LauncherDirGuard;

#[cfg(test)]
pub(crate) async fn seed_broken_project_config(
    name: &str,
) -> (LauncherDirGuard, std::path::PathBuf) {
    let guard = LauncherDirGuard::acquire(name).await;
    let config_dir = guard.root().join("project").join("config");
    std::fs::create_dir_all(&config_dir).expect("создание config");
    std::fs::write(config_dir.join(format!("{name}.toml")), "not [valid toml").expect("битый toml");
    (guard, config_dir)
}

#[cfg(test)]
pub(crate) async fn slow_java_path_update(state: &Mutex<GlobalState>) -> Result<ProjectConfig> {
    update_project_config(state, async |config: &mut ProjectConfig| {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        config.java_path = Some("java-path".to_string());
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests;
