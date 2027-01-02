use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use tauri::State;
use tokio::fs;
use tokio::sync::Mutex;

use crate::commands::install_journal::clear_journal;
use crate::commands::launcher_config::update_launcher_config;
use crate::launcher_server::fetch_project_config;
use crate::log_err;
use crate::log_info;
use crate::minecraft::manifest::VERSION_MANIFEST_URL;
use crate::minecraft::mod_loader::fabric::Fabric;
use crate::minecraft::mod_loader::manifest::loader_index;
use crate::minecraft::mod_loader::{forge::manifest::FORGE, neoforge::manifest::NEOFORGE};
use crate::minecraft::structs::{
    ModLoader as ModLoaderTrait, INDEX_CACHE_FILES, INDEX_CACHE_PREFIXES,
};
use crate::minecraft::vanilla::structs::VanillaVersionsManifest;
use crate::state::config::{
    backup_corrupt_config, is_corrupt_config, load_config, load_config_or_default,
    project_config_write_lock, set_project_config, validate_project_name, validated_project_name,
};
use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
use crate::state::launcher_config::LauncherConfig;
use crate::utils::compare_versions;
use crate::utils::download_file::download_json;
use crate::utils::env_info::{launcher_path, normalize_server_url};
use crate::utils::errors::LauncherError;
use crate::utils::fs_ops::{
    is_not_found_error, list_dir_entries, remove_dir_if_exists, remove_file_if_exists,
};
use crate::utils::tauri_err::CommandResult;

async fn register_project(state: &Mutex<GlobalState>, project_name: &str) -> Result<()> {
    let mut registered = false;
    update_launcher_config(state, |config| {
        if config.has_project(project_name) {
            return;
        }
        config.add_project(project_name);
        registered = true;
    })
    .await?;
    if !registered {
        bail!(LauncherError::ProjectExists(project_name.to_string()));
    }
    Ok(())
}

async fn cleanup_unregistered_project(project_name: &str) {
    if let Err(e) = delete_project_files(project_name).await {
        log_err!("[profile] Не удалось откатить файлы незарегистрированного профиля {project_name}: {e:#}");
    }
}

async fn register_project_or_rollback(
    state: &Mutex<GlobalState>,
    config: &ProjectConfig,
) -> Result<()> {
    if let Err(e) = register_project(state, &config.project_name).await {
        cleanup_unregistered_project(&config.project_name).await;
        return Err(e);
    }
    Ok(())
}

async fn validate_new_project_name(state: &Mutex<GlobalState>, name: &str) -> Result<()> {
    validate_project_name(name)?;

    let trimmed = name.trim();
    let already_registered = {
        let guard = state.lock().await;
        guard
            .launcher_config
            .as_ref()
            .is_some_and(|c| c.has_project(trimmed))
    };
    if already_registered {
        bail!(LauncherError::ProjectExists(trimmed.to_string()));
    }
    match load_config(trimmed).await {
        Ok(_) => bail!(LauncherError::ProjectExists(trimmed.to_string())),
        Err(e) if is_corrupt_config(&e) => backup_corrupt_config(trimmed, &e)?,
        Err(_) => {}
    }
    Ok(())
}

async fn persist_new_project(config: &ProjectConfig) -> Result<()> {
    let result = async {
        let project_dir = launcher_path(Some(&config.project_name))?;
        fs::create_dir_all(&project_dir)
            .await
            .with_context(|| format!("Не удалось создать папку профиля {:?}", project_dir))?;
        config.save_config().await?;
        Ok(())
    }
    .await;
    LauncherError::classify(result, LauncherError::DiskIo)
}

async fn activate_project(state: &Mutex<GlobalState>, config: &ProjectConfig) -> Result<()> {
    set_project_config(state, config.clone()).await
}

async fn commit_new_project(
    state: &Mutex<GlobalState>,
    config: ProjectConfig,
    create_mods_dir: bool,
) -> Result<ProjectConfig> {
    {
        let _write_guard = project_config_write_lock().await;
        validate_new_project_name(state, &config.project_name).await?;

        persist_new_project(&config).await?;
        if create_mods_dir {
            let mods_dir = launcher_path(Some(&config.project_name))?.join("mods");
            fs::create_dir_all(&mods_dir)
                .await
                .with_context(|| format!("Не удалось создать папку модов {:?}", mods_dir))?;
        }

        register_project_or_rollback(state, &config).await?;
    }
    activate_project(state, &config).await?;
    Ok(config)
}

async fn add_server_profile(state: &Mutex<GlobalState>, server_url: &str) -> Result<ProjectConfig> {
    if server_url.trim().is_empty() {
        bail!(LauncherError::ServerUrlMissing);
    }
    let base_url = normalize_server_url(server_url);

    log_info!(
        "[profile] Запрос конфига сервера: {}/v1/launcher/config",
        base_url
    );
    let mut config = fetch_project_config(&base_url).await?;
    config.online = true;
    config.initialized = false;
    config.server_url = Some(base_url);

    let config = commit_new_project(state, config, false).await?;

    log_info!("[profile] Профиль сервера создан: {}", config.project_name);
    Ok(config)
}

async fn add_offline_profile(
    state: &Mutex<GlobalState>,
    name: &str,
    mc_version: &str,
    mod_loader: ModLoader,
    loader_version: Option<String>,
) -> Result<ProjectConfig> {
    if mc_version.trim().is_empty() {
        bail!(LauncherError::InvalidInput(
            "Выберите версию Minecraft".to_string()
        ));
    }

    let loader_version = loader_version.filter(|v| !v.trim().is_empty());
    if mod_loader != ModLoader::Vanilla && loader_version.is_none() {
        bail!(LauncherError::LoaderNotSelected);
    }

    let config = ProjectConfig {
        project_name: name.trim().to_string(),
        mc_version: mc_version.trim().to_string(),
        mod_loader,
        loader_version,
        online: false,
        server_url: None,
        ..ProjectConfig::default()
    };
    let config = commit_new_project(state, config, true).await?;

    log_info!(
        "[profile] Одиночный профиль создан: {}",
        config.project_name
    );
    Ok(config)
}

async fn minecraft_versions(include_snapshots: bool) -> Result<Vec<String>> {
    let manifest_path = launcher_path(None)?
        .join("manifest")
        .join("vanilla_index.json");
    let manifest: VanillaVersionsManifest = LauncherError::classify(
        download_json(Some(VERSION_MANIFEST_URL), &manifest_path)
            .await
            .context("Не удалось получить список версий Minecraft"),
        LauncherError::ManifestParse,
    )?;

    Ok(manifest
        .versions
        .into_iter()
        .filter(|v| include_snapshots || v.version_type == "release")
        .map(|v| v.id)
        .collect())
}

async fn loader_versions(mod_loader: ModLoader, mc_version: &str) -> Result<Vec<String>> {
    if mc_version.trim().is_empty() {
        bail!(LauncherError::InvalidInput(
            "Сначала выберите версию Minecraft".to_string()
        ));
    }

    let versions = match mod_loader {
        ModLoader::Vanilla => Vec::new(),
        ModLoader::Fabric => {
            let probe = ProjectConfig {
                mc_version: mc_version.to_string(),
                ..ProjectConfig::default()
            };
            LauncherError::classify(
                Fabric
                    .versions(&probe)
                    .await
                    .with_context(|| format!("Нет версий Fabric для Minecraft {}", mc_version)),
                LauncherError::ManifestParse,
            )?
            .into_iter()
            .map(|v| v.id)
            .collect()
        }
        ModLoader::Forge => pick_maven_versions(
            LauncherError::classify(loader_index(&FORGE).await, LauncherError::ManifestParse)?,
            mc_version,
        ),
        ModLoader::NeoForge => pick_maven_versions(
            LauncherError::classify(loader_index(&NEOFORGE).await, LauncherError::ManifestParse)?,
            mc_version,
        ),
    };

    Ok(versions)
}

fn pick_maven_versions(index: BTreeMap<String, Vec<String>>, mc_version: &str) -> Vec<String> {
    let mut versions = index.get(mc_version).cloned().unwrap_or_default();
    versions.sort_by(|a, b| compare_versions(b, a));
    versions
}

#[tauri::command]
pub async fn create_server_profile(
    state: State<'_, Mutex<GlobalState>>,
    server_url: String,
) -> CommandResult<ProjectConfig> {
    Ok(add_server_profile(state.inner(), &server_url).await?)
}

#[tauri::command]
pub async fn get_server_connect_url(project_name: String) -> CommandResult<String> {
    let config = load_config(&project_name)
        .await
        .with_context(|| format!("Не удалось прочитать конфиг проекта {project_name}"))?;
    if !config.online {
        return Err(LauncherError::OfflineProfile(
            "ссылка для подключения доступна только в серверных профилях".to_string(),
        )
        .into());
    }
    let url = config
        .resolved_server_url()
        .ok_or(LauncherError::ServerUrlMissing)?;
    Ok(url)
}

#[tauri::command]
pub async fn create_offline_profile(
    state: State<'_, Mutex<GlobalState>>,
    name: String,
    mc_version: String,
    mod_loader: ModLoader,
    loader_version: Option<String>,
) -> CommandResult<ProjectConfig> {
    Ok(add_offline_profile(
        state.inner(),
        &name,
        &mc_version,
        mod_loader,
        loader_version,
    )
    .await?)
}

#[tauri::command]
pub async fn save_current_project(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<()> {
    update_launcher_config(&state, |config| {
        config.current_project = Some(project_name.clone());
    })
    .await?;
    Ok(())
}

async fn delete_project_files(project_name: &str) -> Result<()> {
    let config_path = launcher_path(Some("config"))?.join(format!("{}.toml", project_name));
    remove_file_if_exists(&config_path)
        .await
        .with_context(|| format!("Не удалось удалить конфиг проекта {:?}", config_path))?;

    let aux_paths = [
        (
            launcher_path(Some("config"))?.join(format!("{}.models.json", project_name)),
            "манифест моделей",
        ),
        (
            launcher_path(None)?
                .join("manifest")
                .join(format!("installed_{}.json", project_name)),
            "install-манифест",
        ),
    ];
    for (path, label) in aux_paths {
        if let Err(e) = remove_file_if_exists(&path).await {
            log_err!("Не удалось удалить {label} проекта {project_name} ({path:?}): {e}");
        }
    }

    if let Err(e) = clear_journal(project_name).await {
        log_err!("Не удалось удалить журнал установки проекта {project_name}: {e:#}");
    }

    let project_dir = launcher_path(Some(project_name))?;
    let removal = remove_dir_if_exists(&project_dir)
        .await
        .with_context(|| format!("Не удалось удалить папку проекта {:?}", project_dir));
    LauncherError::classify(removal, LauncherError::DiskIo)?;

    Ok(())
}

async fn delete_project_credentials(project_name: &str, logins: Vec<String>) -> Result<()> {
    crate::commands::auth::wipe_project_credentials(project_name, &logins).await
}

async fn delete_named_project(
    state: &Mutex<GlobalState>,
    project_name: &str,
) -> Result<LauncherConfig> {
    let _launch_guard = crate::state::launch_state::try_acquire_launch_step()?;
    let project_name = validated_project_name(project_name)?;
    let registered = {
        let guard = state.lock().await;
        guard
            .launcher_config
            .as_ref()
            .is_some_and(|c| c.has_project(project_name))
    };
    if !registered {
        bail!(LauncherError::InvalidInput(format!(
            "Проект \"{}\" не найден",
            project_name
        )));
    }
    let env_project = crate::utils::env_info::get_default_project_name();
    if !crate::utils::env_info::is_offline_build()
        && !env_project.is_empty()
        && project_name == env_project
    {
        bail!(LauncherError::ProjectProtected(project_name.to_string()));
    }
    if let Some(username) = crate::minecraft::process::project_game_username(project_name) {
        bail!(LauncherError::ProjectGameRunning(
            project_name.to_string(),
            username,
        ));
    }

    let saved_logins = {
        let guard = state.lock().await;
        guard
            .launcher_config
            .as_ref()
            .map(|c| c.get_logins(project_name))
            .unwrap_or_default()
    };

    let deleting_current = {
        let guard = state.lock().await;
        guard.project_config.project_name == project_name
    };
    let next_config = if deleting_current {
        let next_name = {
            let guard = state.lock().await;
            guard
                .launcher_config
                .as_ref()
                .and_then(|c| c.project_names.iter().find(|p| *p != project_name).cloned())
        };
        Some(match next_name.as_deref() {
            Some(name) => load_config_or_default(name).await?,
            None => ProjectConfig::default(),
        })
    } else {
        None
    };
    if let Some(next_config) = next_config {
        set_project_config(state, next_config).await?;
        let mut guard = state.lock().await;
        guard.session = None;
    }

    delete_project_files(project_name).await?;

    delete_project_credentials(project_name, saved_logins).await?;

    let config = update_launcher_config(state, |config| {
        config.remove_project(project_name);
    })
    .await?;

    log_info!("[profile] Проект {} удалён", project_name);
    Ok(config)
}

#[tauri::command]
pub async fn delete_project(
    state: State<'_, Mutex<GlobalState>>,
    project_name: String,
) -> CommandResult<LauncherConfig> {
    Ok(delete_named_project(state.inner(), &project_name).await?)
}

#[tauri::command]
pub async fn get_minecraft_versions(include_snapshots: bool) -> CommandResult<Vec<String>> {
    Ok(minecraft_versions(include_snapshots).await?)
}

#[tauri::command]
pub async fn get_loader_versions(
    mod_loader: ModLoader,
    mc_version: String,
) -> CommandResult<Vec<String>> {
    Ok(loader_versions(mod_loader, &mc_version).await?)
}

async fn purge_manifest_index_cache(manifest_dir: &std::path::Path) -> Result<usize> {
    if !tokio::fs::try_exists(manifest_dir).await.unwrap_or(false) {
        return Ok(0);
    }
    let entries = match list_dir_entries(manifest_dir).await {
        Ok(entries) => entries,
        Err(e) if is_not_found_error(&e) => return Ok(0),
        Err(e) => {
            return LauncherError::classify(
                Err(e).with_context(|| format!("Не удалось прочитать {:?}", manifest_dir)),
                LauncherError::DiskIo,
            );
        }
    };
    let mut removed = 0usize;
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_index = INDEX_CACHE_FILES.contains(&name.as_str())
            || INDEX_CACHE_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix));
        if !is_index {
            continue;
        }
        match remove_file_if_exists(&entry.path()).await {
            Ok(()) => {
                log_info!("[manifests] Удалён кэш: {}", name);
                removed += 1;
            }
            Err(e) => {
                log_err!("[manifests] Не удалось удалить кэш {}: {}", name, e);
            }
        }
    }
    Ok(removed)
}

#[tauri::command]
pub async fn refresh_manifests() -> CommandResult<String> {
    let manifest_dir = launcher_path(None)?.join("manifest");
    let removed = purge_manifest_index_cache(&manifest_dir).await?;

    log_info!(
        "[manifests] Удалено файлов: {}, индексы будут скачаны заново",
        removed
    );

    LauncherError::classify(
        minecraft_versions(false).await,
        LauncherError::ManifestParse,
    )?;
    LauncherError::classify(loader_index(&FORGE).await, LauncherError::ManifestParse)?;
    LauncherError::classify(loader_index(&NEOFORGE).await, LauncherError::ManifestParse)?;

    Ok(format!("Манифесты обновлены (удалено кэшей: {})", removed))
}

#[cfg(test)]
mod tests;
