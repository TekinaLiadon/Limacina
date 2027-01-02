use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use tokio::sync::Mutex;

use crate::commands::dto::create_mod_loader;
use crate::commands::game_options::{
    clear_pending_after_install, install_game_options, install_options_for_project, GameOptions,
};
use crate::java::alternative_java::{
    cancel_alt_java_download, download_alt_java, get_java_distributions_list, JavaDistribution,
};
use crate::java::install_java;
use crate::java::parse_java_major;
use crate::java::resolve_java_version;
use crate::launcher_server::downloader::{
    download_additive_files, download_all_files, download_sync_files, OPTIONAL_MODS_ENDPOINT,
};
use crate::minecraft::structs::MinecraftLoader;
use crate::state::config::{current_project_config, update_project_config};
use crate::state::dto::ModLoader as ConfigModLoader;
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::state::launch_state::{try_acquire_launch_step, LaunchStepGuard};
use crate::utils::env_info::{is_offline_build, is_safe_relative_path, launcher_path};
use crate::utils::errors::LauncherError;
use crate::utils::http::{bounded_error_body, fetch_hash_map, http_client, MAX_JSON_BODY_BYTES};
use crate::{log_err, log_info, minecraft::vanilla::Vanilla, utils::tauri_err::CommandResult};
use serde::Serialize;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub async fn download_minecraft(
    state: tauri::State<'_, Mutex<GlobalState>>,
    options: Option<GameOptions>,
) -> CommandResult<()> {
    let _guard = try_acquire_launch_step()?;
    download_minecraft_inner(state.inner(), options.as_ref()).await
}

async fn store_java_install(
    state: &Mutex<GlobalState>,
    target: &ProjectConfig,
    java_path: String,
    java_major: u32,
) -> Result<bool> {
    let stored = update_project_config(state, async |stored: &mut ProjectConfig| {
        if stored.project_name == target.project_name {
            stored.java_path = Some(java_path);
            stored.java_version = Some(java_major);
        }
        Ok(())
    })
    .await?;
    Ok(stored.project_name == target.project_name)
}

async fn persist_java_install(
    state: &Mutex<GlobalState>,
    project_config: &ProjectConfig,
    java_path: &Path,
    java_version: &str,
    target_log: &str,
) -> Result<()> {
    let java_major = parse_java_major(java_version)?;
    if !store_java_install(
        state,
        project_config,
        java_path.to_string_lossy().into_owned(),
        java_major,
    )
    .await?
    {
        log_info!(
            "[java] Проект сменился во время установки {target_log}, путь Java не записан (цель: {})",
            project_config.project_name
        );
    }
    Ok(())
}

async fn store_loader_version(
    state: &Mutex<GlobalState>,
    target: &ProjectConfig,
    version: String,
) -> Result<bool> {
    let record = version.clone();
    let stored = update_project_config(state, async |stored: &mut ProjectConfig| {
        if stored.project_name == target.project_name
            && stored.mc_version == target.mc_version
            && stored.mod_loader == target.mod_loader
            && stored.loader_version.is_none()
        {
            stored.loader_version = Some(record);
        }
        Ok(())
    })
    .await?;
    Ok(stored.project_name == target.project_name
        && stored.loader_version.as_deref() == Some(version.as_str()))
}

async fn download_minecraft_inner(
    state: &Mutex<GlobalState>,
    options: Option<&GameOptions>,
) -> CommandResult<()> {
    let mut project_config = current_project_config(state).await?;
    let mod_loader = project_config.mod_loader.clone();

    let loader_manifest = if matches!(mod_loader, ConfigModLoader::Vanilla) {
        None
    } else {
        let loader = create_mod_loader(&mod_loader)?;
        let manifest = LauncherError::classify(
            loader.versions(&project_config).await,
            LauncherError::ManifestParse,
        )?;
        if project_config.loader_version.is_none() {
            let version = LauncherError::classify(
                loader
                    .latest_version(&project_config, &manifest)
                    .await
                    .with_context(|| {
                        format!(
                            "Не удалось определить последнюю версию загрузчика модов (проект: {})",
                            project_config.project_name
                        )
                    }),
                LauncherError::ManifestParse,
            )?;
            if !store_loader_version(state, &project_config, version.clone()).await? {
                log_info!(
                    "[minecraft] loader_version не записан: активный проект изменился во время установки (цель: {})",
                    project_config.project_name
                );
            }
            project_config.loader_version = Some(version);
        }
        Some(manifest)
    };

    LauncherError::classify(
        Vanilla.setup(&project_config).await,
        LauncherError::GameDownload,
    )?;

    let project_name = project_config.project_name.clone();
    let game_dir = launcher_path(Some(&project_name))?;
    let install_options = install_options_for_project(&project_name, options).await?;
    install_game_options(
        &game_dir,
        &project_config.mc_version,
        install_options.as_ref(),
    )
    .await?;
    clear_pending_after_install(&project_name, &game_dir).await?;

    if let Some(manifest) = loader_manifest {
        let loader = create_mod_loader(&mod_loader)?;
        LauncherError::classify(
            loader.setup(&project_config, &manifest).await,
            LauncherError::LoaderSetup,
        )?;
    }

    Ok(())
}

async fn launch_step_project(
    state: &Mutex<GlobalState>,
) -> Result<(LaunchStepGuard, ProjectConfig)> {
    let guard = try_acquire_launch_step()?;
    let project_config = current_project_config(state).await?;
    Ok((guard, project_config))
}

#[tauri::command]
pub async fn download_server_file(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    let (_guard, project_config) = launch_step_project(state.inner()).await?;
    download_all_files(project_config.project_name, &state).await?;
    Ok(())
}

#[tauri::command]
pub async fn download_java(state: tauri::State<'_, Mutex<GlobalState>>) -> CommandResult<()> {
    let (_guard, project_config) = launch_step_project(state.inner()).await?;
    let (java_path, java_version) =
        LauncherError::classify(install_java(&project_config).await, LauncherError::Java)?;
    persist_java_install(
        state.inner(),
        &project_config,
        &java_path,
        &java_version,
        "Java",
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn download_server_additive(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    let (_guard, project_config) = launch_step_project(state.inner()).await?;
    download_additive_files(project_config.project_name, &state).await?;
    Ok(())
}

#[tauri::command]
pub async fn download_server_sync(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    let (_guard, project_config) = launch_step_project(state.inner()).await?;
    download_sync_files(project_config.project_name, &state).await?;
    Ok(())
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OptionalModEntry {
    pub path: String,
    pub hash: String,
}

async fn fetch_optional_mods_inner(state: &Mutex<GlobalState>) -> Result<Vec<OptionalModEntry>> {
    let config = current_project_config(state).await?;
    if !config.online || is_offline_build() {
        return Ok(Vec::new());
    }
    let Some(server_url) = config.resolved_server_url() else {
        log_info!("[optional-mods] Адрес сервера не задан, список необязательных модов пуст");
        return Ok(Vec::new());
    };
    let url = format!("{server_url}{OPTIONAL_MODS_ENDPOINT}");
    log_info!("[optional-mods] Запрос списка необязательных модов: {url}");
    let (list, _) = fetch_hash_map(
        http_client(),
        &url,
        MAX_JSON_BODY_BYTES,
        || format!("Не удалось отправить запрос списка необязательных модов на {url}"),
        |status, body| {
            let bounded = bounded_error_body(body);
            log_err!("[optional-mods] Сервер вернул {status}: {bounded}");
            format!(
                "Сервер вернул {status} при запросе списка необязательных модов ({url}): {bounded}"
            )
        },
        |error| {
            anyhow::Error::new(error).context(format!(
                "Не удалось распарсить JSON списка необязательных модов ({url})"
            ))
        },
    )
    .await?;
    let mut entries: Vec<(String, OptionalModEntry)> = Vec::new();
    for (key, hash) in list {
        if !is_safe_relative_path(&key) {
            log_err!("[optional-mods] Небезопасный путь из списка отброшен: {key}");
            continue;
        }
        let file_name = key
            .strip_prefix("optional-mods/")
            .unwrap_or(&key)
            .to_string();
        entries.push((file_name, OptionalModEntry { path: key, hash }));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let result: Vec<OptionalModEntry> = entries.into_iter().map(|(_, entry)| entry).collect();
    if result.is_empty() {
        log_info!("[optional-mods] Список необязательных модов пуст");
    } else {
        log_info!(
            "[optional-mods] Получено записей необязательных модов: {}",
            result.len()
        );
    }
    Ok(result)
}

#[tauri::command]
pub async fn fetch_optional_mods(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<Vec<OptionalModEntry>> {
    fetch_optional_mods_inner(state.inner())
        .await
        .map_err(crate::utils::tauri_err::CommandError::from)
}

async fn ensure_mods_dir(project: &str) -> Result<PathBuf> {
    let mods_dir = launcher_path(Some(project))?.join("mods");
    tokio::fs::create_dir_all(&mods_dir)
        .await
        .with_context(|| format!("Не удалось создать папку модов {mods_dir:?}"))?;
    Ok(mods_dir)
}

#[tauri::command]
pub async fn open_mods_folder(
    app: tauri::AppHandle,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    let project = current_project_config(state.inner()).await?.project_name;
    let mods_dir = ensure_mods_dir(&project).await?;
    app.opener()
        .open_path(mods_dir.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| anyhow!("Не удалось открыть папку модов: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn get_java_distributions() -> CommandResult<Vec<JavaDistribution>> {
    Ok(get_java_distributions_list())
}

#[tauri::command]
pub async fn get_java_version(mc_version: String) -> CommandResult<String> {
    Ok(resolve_java_version(&mc_version).await)
}

#[tauri::command]
pub async fn download_alternative_java(
    state: tauri::State<'_, Mutex<GlobalState>>,
    distribution: String,
    java_version: Option<String>,
    replace_default: bool,
) -> CommandResult<()> {
    let project_config = current_project_config(state.inner()).await?;
    let (java_path, alt_java_version) = LauncherError::classify(
        download_alt_java(
            &distribution,
            java_version.as_deref(),
            &project_config.mc_version,
        )
        .await,
        LauncherError::Java,
    )?;
    if replace_default {
        persist_java_install(
            state.inner(),
            &project_config,
            &java_path,
            &alt_java_version,
            "альтернативной Java",
        )
        .await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn cancel_alternative_java() -> CommandResult<bool> {
    Ok(cancel_alt_java_download())
}

#[cfg(test)]
mod tests;
