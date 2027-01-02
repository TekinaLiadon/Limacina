use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use tokio::sync::Mutex;

use crate::modrinth::client;
use crate::modrinth::install::{
    check_updates, install_project, sync_installed_from_scan, uninstall_project, InstallContext,
};
use crate::modrinth::modset::{
    self, ensure_modrinth_id, ModsetEntry, ModsetRecord, ModsetRemovalFailure, ModsetUnresolved,
};
use crate::modrinth::structs::{ModrinthManifest, ModrinthProject, ModrinthVersion, SearchHit};
use crate::state::config::current_project_config;
use crate::state::dto::{GlobalState, ModLoader};
use crate::utils::env_info::launcher_path;
use crate::utils::errors::LauncherError;
use crate::utils::tauri_err::CommandResult;
use crate::{log_err, log_info};

const SEARCH_PAGE_LIMIT: u32 = 20;

#[derive(Serialize)]
pub struct SearchDto {
    pub hits: Vec<SearchHit>,
    pub total: u32,
    pub offset: u32,
    pub limit: u32,
    pub version_numbers: std::collections::HashMap<String, String>,
    pub version_numbers_failed: bool,
}

#[derive(Serialize)]
pub struct ProjectDetails {
    pub project: ModrinthProject,
    pub versions: Vec<ModrinthVersion>,
    pub versions_failed: bool,
}

#[derive(Serialize, Clone)]
pub struct InstalledMod {
    pub project_id: String,
    pub slug: Option<String>,
    pub title: String,
    pub icon_url: Option<String>,
    pub filename: String,
    pub version_number: String,
    pub sha1: String,
}

#[derive(Serialize, Clone)]
pub struct ModrinthUpdate {
    pub project_id: String,
    pub current_version: String,
    pub available_version: Option<String>,
}

#[derive(Serialize)]
pub struct InstallResult {
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug)]
struct ProfileContext {
    project_name: String,
    loaders: Vec<String>,
    game_versions: Vec<String>,
}

fn loader_key(loader: &ModLoader) -> Option<String> {
    match loader {
        ModLoader::Fabric => Some("fabric".to_string()),
        ModLoader::Forge => Some("forge".to_string()),
        ModLoader::NeoForge => Some("neoforge".to_string()),
        ModLoader::Vanilla => None,
    }
}

async fn profile_context(state: &Mutex<GlobalState>) -> Result<ProfileContext> {
    let config = current_project_config(state).await?;
    if config.online {
        return Err(anyhow!(LauncherError::OfflineProfile(
            "моды Modrinth доступны только в одиночных профилях".to_string()
        )));
    }
    if config.mod_loader == ModLoader::Vanilla {
        return Err(anyhow!(LauncherError::InvalidInput(
            "моды Modrinth требуют загрузчик модов: выберите Fabric, Forge или NeoForge для профиля"
                .to_string()
        )));
    }
    let loaders = loader_key(&config.mod_loader).into_iter().collect();
    Ok(ProfileContext {
        project_name: config.project_name.clone(),
        loaders,
        game_versions: vec![config.mc_version.clone()],
    })
}

async fn install_context(state: &Mutex<GlobalState>) -> Result<InstallContext> {
    let profile = profile_context(state).await?;
    let base = launcher_path(Some(&profile.project_name))?;
    Ok(InstallContext {
        loaders: profile.loaders,
        game_versions: profile.game_versions,
        mods_dir: base.join("mods"),
        manifest_path: base.join("modrinth.json"),
    })
}

#[tauri::command]
pub async fn modrinth_search(
    query: Option<String>,
    index: Option<String>,
    categories: Vec<String>,
    offset: u32,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<SearchDto> {
    let profile = profile_context(&state).await?;

    let mut facets: Vec<Vec<String>> = vec![
        vec!["project_type:mod".to_string()],
        profile
            .game_versions
            .iter()
            .map(|v| format!("versions:{}", v))
            .collect(),
    ];
    if let Some(loader) = profile.loaders.first() {
        facets.push(vec![format!("categories:{}", loader)]);
    }
    if !categories.is_empty() {
        facets.push(
            categories
                .iter()
                .map(|c| format!("categories:{}", c))
                .collect(),
        );
    }

    let result = LauncherError::classify(
        client::search(
            query.as_deref().unwrap_or(""),
            &facets,
            index.as_deref().unwrap_or("relevance"),
            offset,
            SEARCH_PAGE_LIMIT,
        )
        .await,
        LauncherError::Modrinth,
    )?;

    let version_ids: Vec<String> = result
        .hits
        .iter()
        .filter_map(|h| h.latest_version.clone())
        .collect();
    let mut version_numbers_failed = false;
    let version_numbers: std::collections::HashMap<String, String> = if version_ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        match client::get_versions(&version_ids).await {
            Ok(versions) => versions
                .into_iter()
                .map(|v| (v.project_id, v.version_number))
                .collect(),
            Err(e) => {
                log_err!("[modrinth] Не удалось определить версии из поиска: {}", e);
                version_numbers_failed = true;
                std::collections::HashMap::new()
            }
        }
    };

    Ok(SearchDto {
        hits: result.hits,
        total: result.total,
        offset: result.offset,
        limit: result.limit,
        version_numbers,
        version_numbers_failed,
    })
}

#[tauri::command]
pub async fn modrinth_project(
    id: String,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<ProjectDetails> {
    ensure_modrinth_id(&id, "мода")?;
    profile_context(&state).await?;
    let project = LauncherError::classify(
        client::get_project(&id)
            .await
            .context("Не удалось получить информацию о моде"),
        LauncherError::Modrinth,
    )?;
    let mut versions_failed = false;
    let versions = match client::get_project_versions(&id, &[], &[]).await {
        Ok(versions) => versions,
        Err(e) => {
            log_err!("[modrinth] Не удалось получить версии мода {}: {}", id, e);
            versions_failed = true;
            Vec::new()
        }
    };
    Ok(ProjectDetails {
        project,
        versions,
        versions_failed,
    })
}

#[tauri::command]
pub async fn modrinth_installed(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<Vec<InstalledMod>> {
    let ctx = install_context(&state).await?;

    let manifest: ModrinthManifest = LauncherError::classify(
        sync_installed_from_scan(&ctx).await,
        LauncherError::Modrinth,
    )?;
    let mut mods: Vec<InstalledMod> = manifest
        .mods
        .into_values()
        .map(|entry| InstalledMod {
            project_id: entry.project_id,
            slug: entry.slug,
            title: entry.title,
            icon_url: entry.icon_url,
            filename: entry.filename,
            version_number: entry.version_number,
            sha1: entry.sha1,
        })
        .collect();
    mods.sort_by_key(|a| a.title.to_lowercase());
    Ok(mods)
}

#[tauri::command]
pub async fn modrinth_check_updates(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<Vec<ModrinthUpdate>> {
    let ctx = install_context(&state).await?;
    let checks = LauncherError::classify(check_updates(&ctx).await, LauncherError::Modrinth)?;
    Ok(checks
        .into_iter()
        .map(|c| ModrinthUpdate {
            project_id: c.project_id,
            current_version: c.current_version,
            available_version: c.available_version,
        })
        .collect())
}

#[tauri::command]
pub async fn modrinth_install(
    project_id: String,
    version_id: Option<String>,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<InstallResult> {
    ensure_modrinth_id(&project_id, "мода")?;
    if let Some(version_id) = &version_id {
        ensure_modrinth_id(version_id, "версии")?;
    }
    let ctx = install_context(&state).await?;
    let report = LauncherError::classify(
        install_project(&ctx, &project_id, version_id.as_deref()).await,
        LauncherError::Modrinth,
    )?;
    log_info!(
        "[modrinth] Установка завершена: установлено {}, пропущено {}",
        report.installed.len(),
        report.skipped.len()
    );
    Ok(InstallResult {
        installed: report.installed,
        skipped: report.skipped,
    })
}

#[tauri::command]
pub async fn modrinth_uninstall(
    project_id: String,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    ensure_modrinth_id(&project_id, "мода")?;
    let ctx = install_context(&state).await?;
    LauncherError::classify(
        uninstall_project(&ctx, &project_id).await,
        LauncherError::Modrinth,
    )?;
    Ok(())
}

#[derive(Serialize)]
pub struct ModrinthExportReport {
    pub mods: Vec<ModsetRecord>,
    pub unresolved: Vec<ModsetUnresolved>,
}

#[derive(Serialize)]
pub struct ModrinthImportPreview {
    #[serde(rename = "formatVersion")]
    pub format_version: u32,
    pub entries: Vec<ModsetEntry>,
}

#[derive(Serialize)]
pub struct ModrinthImportReport {
    pub entries: Vec<ModsetEntry>,
    pub removed: Vec<String>,
    pub failed_removals: Vec<ModsetRemovalFailure>,
    pub cleanup_requested: bool,
    pub cleanup_skipped: bool,
}

#[tauri::command]
pub async fn modrinth_export_prepare(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<ModrinthExportReport> {
    let ctx = install_context(&state).await?;
    let (mods, unresolved) =
        LauncherError::classify(modset::export_prepare(&ctx).await, LauncherError::Modrinth)?;
    Ok(ModrinthExportReport { mods, unresolved })
}

#[tauri::command]
pub async fn modrinth_export_save(path: String, mods: Vec<ModsetRecord>) -> CommandResult<()> {
    LauncherError::classify(
        modset::export_save(&path, &mods).await,
        LauncherError::Modrinth,
    )?;
    Ok(())
}

#[tauri::command]
pub async fn modrinth_import_preview(content: String) -> CommandResult<ModrinthImportPreview> {
    let parsed = LauncherError::classify(modset::parse_modset(&content), LauncherError::Modrinth)?;
    Ok(ModrinthImportPreview {
        format_version: parsed.format_version,
        entries: parsed.entries,
    })
}

#[tauri::command]
pub async fn modrinth_import_apply(
    content: String,
    remove_missing: Option<bool>,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<ModrinthImportReport> {
    let ctx = install_context(&state).await?;
    let outcome = LauncherError::classify(
        modset::import_apply(&ctx, &content, remove_missing.unwrap_or(false)).await,
        LauncherError::Modrinth,
    )?;
    log_info!(
        "[modrinth] Импорт набора завершён: {} записей в отчёте, удалено файлов: {}",
        outcome.entries.len(),
        outcome.removed.len()
    );
    Ok(ModrinthImportReport {
        entries: outcome.entries,
        removed: outcome.removed,
        failed_removals: outcome.failed_removals,
        cleanup_requested: outcome.cleanup_requested,
        cleanup_skipped: outcome.cleanup_skipped,
    })
}

#[cfg(test)]
mod tests;
