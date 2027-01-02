use anyhow::{Context, Result};
use std::path::PathBuf;
use tokio::fs;
use tokio::sync::Mutex;

use crate::commands::launcher_config::update_launcher_config;
use crate::launcher_server::fetch_project_config;
use crate::log_err;
use crate::state::config::validate_project_name;
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::state::launcher_config::LauncherConfig;
use crate::utils::blocking;
use crate::utils::download_file::write_atomic;
use crate::utils::env_info::{
    default_server_url, get_launcher_name, normalize_server_url, path_from_mixed_separators,
};
use crate::utils::errors::LauncherError;

#[derive(Debug)]
pub struct InitPaths {
    pub base: PathBuf,
    pub project: PathBuf,
    pub config: PathBuf,
    pub manifest: PathBuf,
    pub java: PathBuf,
}

impl InitPaths {
    pub fn new(parent_path: &str) -> Result<Self> {
        let name = get_launcher_name();
        let base = crate::utils::env_info::canonicalize_parent_path(parent_path)?.join(&name);
        Ok(Self::from_base(base))
    }

    pub fn from_base(base: PathBuf) -> Self {
        Self {
            project: base.join("project"),
            config: base.join("project").join("config"),
            manifest: base.join("manifest"),
            java: base.join("java"),
            base,
        }
    }

    pub fn create_base_dirs(&self) -> Result<()> {
        LauncherError::classify(self.create_base_dirs_inner(), LauncherError::DiskIo)
    }

    fn create_base_dirs_inner(&self) -> Result<()> {
        for dir in [
            &self.base,
            &self.project,
            &self.config,
            &self.manifest,
            &self.java,
        ] {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Не удалось создать папку \"{}\"", dir.display()))?;
        }
        Ok(())
    }
}

pub async fn ensure_launcher_dirs(parent_path: &str, error_context: &str) -> Result<String> {
    let parent = parent_path.to_string();
    blocking(error_context, move || -> Result<String> {
        let paths = InitPaths::new(&parent)?;
        paths.create_base_dirs()?;
        Ok(paths.base.to_string_lossy().to_string())
    })
    .await?
}

pub async fn init_launcher(
    state: &Mutex<GlobalState>,
    parent_path: &str,
) -> Result<LauncherConfig> {
    let launcher_path =
        ensure_launcher_dirs(parent_path, "Не удалось инициализировать лаунчер").await?;

    update_launcher_config(state, |config| {
        config.apply_default_project();
        config.normalize_current_project();
        config.launcher_path = launcher_path;
    })
    .await
}

pub async fn init_project_config(
    launcher_path: &str,
    project_name: &str,
    server_url: Option<&str>,
) -> Result<ProjectConfig> {
    let config_dir = path_from_mixed_separators(launcher_path)
        .join("project")
        .join("config");
    fs::create_dir_all(&config_dir)
        .await
        .context("Не удалось создать папку конфигурации проекта")?;

    if !project_name.is_empty() {
        validate_project_name(project_name)?;
        let toml_path = config_dir.join(format!("{}.toml", project_name));
        if toml_path.exists() {
            let parsed = fs::read_to_string(&toml_path)
                .await
                .map_err(|e| {
                    anyhow::Error::new(e).context(format!("Не удалось прочитать {toml_path:?}"))
                })
                .and_then(|content| {
                    toml::from_str::<ProjectConfig>(&content).map_err(|e| {
                        anyhow::Error::new(e).context(format!("Не удалось разобрать {toml_path:?}"))
                    })
                });
            match parsed {
                Ok(config) => return Ok(config),
                Err(e) => {
                    log_err!(
                        "Конфиг проекта {project_name} повреждён: {e:#}, пересоздаём с сервера"
                    );
                    let broken_path = config_dir.join(format!("{project_name}.toml.broken"));
                    let _ = fs::remove_file(&broken_path).await;
                    if let Err(rename_err) = fs::rename(&toml_path, &broken_path).await {
                        log_err!(
                            "Не удалось сохранить битый конфиг в {broken_path:?}: {rename_err:#}"
                        );
                    }
                }
            }
        }
    }

    let base_url = match server_url {
        Some(url) => normalize_server_url(url),
        None => default_server_url().ok_or_else(|| {
            anyhow::Error::new(LauncherError::Offline(
                "конфиг проекта доступен только с сервера".to_string(),
            ))
        })?,
    };
    let mut config = fetch_project_config(&base_url).await?;

    if !project_name.is_empty() {
        config.project_name = project_name.to_string();
    } else {
        validate_project_name(&config.project_name)?;
    }
    config.initialized = false;
    config.server_url = server_url.map(normalize_server_url);

    let toml_path = config_dir.join(format!("{}.toml", config.project_name));
    let toml_string =
        toml::to_string_pretty(&config).context("Не удалось сериализовать конфиг проекта")?;
    write_atomic(&toml_path, toml_string.as_bytes())
        .await
        .context("Не удалось сохранить конфиг проекта на диск")?;
    Ok(config)
}

#[cfg(test)]
mod tests;
