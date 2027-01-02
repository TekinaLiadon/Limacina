use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use tokio::sync::Semaphore;

use crate::log_err;
use crate::log_info;
use crate::modrinth::client;
use crate::modrinth::structs::{ModrinthFile, ModrinthManifest, ModrinthVersion};
use crate::utils::errors::LauncherError;
use crate::utils::semaphore::MAX_CONCURRENT_DOWNLOADS;

use super::apply::InstallContext;

#[derive(Debug, Clone)]
pub(super) struct DependencyRef {
    project_id: Option<String>,
    version_id: Option<String>,
}

pub(super) async fn resolve_project(
    ctx: &InstallContext,
    project_id: &str,
    pinned_version_id: Option<&str>,
    visited: &mut HashSet<String>,
    resolved: &mut Vec<ModrinthVersion>,
    installed: &ModrinthManifest,
) -> Result<()> {
    let version = match pinned_version_id {
        Some(version_id) => resolve_pinned_version(ctx, project_id, version_id).await?,
        None => resolve_latest_version(ctx, project_id).await?,
    };
    log_info!(
        "[modrinth] Выбрана версия {} ({}) для проекта {}",
        version.version_number,
        version.id,
        project_id
    );
    ensure_no_incompatible_dependencies(&version, installed).await?;
    visited.insert(project_id.to_string());
    resolved.push(version.clone());

    let mut wave: Vec<DependencyRef> = required_dependencies(&version);
    while !wave.is_empty() {
        wave = resolve_dependency_wave(ctx, wave, visited, resolved, installed).await?;
    }
    Ok(())
}

pub(super) fn required_dependencies(version: &ModrinthVersion) -> Vec<DependencyRef> {
    version
        .dependencies
        .iter()
        .filter(|dependency| dependency.dependency_type == "required")
        .filter(|dependency| dependency.project_id.is_some() || dependency.version_id.is_some())
        .map(|dependency| DependencyRef {
            project_id: dependency.project_id.clone(),
            version_id: dependency.version_id.clone(),
        })
        .collect()
}

pub(super) async fn ensure_no_incompatible_dependencies(
    version: &ModrinthVersion,
    installed: &ModrinthManifest,
) -> Result<()> {
    for dependency in &version.dependencies {
        if dependency.dependency_type != "incompatible" {
            continue;
        }
        let Some(project_id) = dependency.project_id.as_deref() else {
            log_info!(
                "[modrinth] Зависимость типа incompatible версии {} без project_id не может быть проверена",
                version.version_number
            );
            continue;
        };
        let Some(entry) = installed.mods.get(project_id) else {
            continue;
        };
        return Err(LauncherError::Modrinth(format!(
            "Мод {} несовместим с установленным {} {}: установка отменена",
            version.version_number, entry.title, entry.version_number
        ))
        .into());
    }
    Ok(())
}

pub(super) async fn resolve_dependency_wave(
    ctx: &InstallContext,
    wave: Vec<DependencyRef>,
    visited: &mut HashSet<String>,
    resolved: &mut Vec<ModrinthVersion>,
    installed: &ModrinthManifest,
) -> Result<Vec<DependencyRef>> {
    let mut planned: Vec<DependencyRef> = Vec::new();
    let mut planned_ids: HashSet<String> = HashSet::new();
    for dependency in wave {
        let Some(project_id) = dependency.project_id.as_ref() else {
            planned.push(dependency);
            continue;
        };
        if !planned_ids.insert(project_id.clone()) {
            continue;
        }
        if visited.contains(project_id) {
            continue;
        }
        planned.push(dependency);
    }
    if planned.is_empty() {
        return Ok(Vec::new());
    }

    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS));
    let futures = planned.into_iter().map(|dependency| {
        let semaphore = Arc::clone(&semaphore);
        async move {
            let _permit = semaphore.acquire_owned().await.map_err(|_| {
                LauncherError::Modrinth("Семафор резолва зависимостей закрыт".to_string())
            })?;
            resolve_dependency(ctx, &dependency, installed).await
        }
    });
    let results = futures::future::join_all(futures).await;

    let mut next_wave: Vec<DependencyRef> = Vec::new();
    for result in results {
        let version = result?;
        if !visited.insert(version.project_id.clone()) {
            continue;
        }
        ensure_no_incompatible_dependencies(&version, installed).await?;
        log_info!(
            "[modrinth] Зависимость {}: версия {} ({})",
            version.project_id,
            version.version_number,
            version.id
        );
        resolved.push(version.clone());
        next_wave.extend(required_dependencies(&version));
    }
    Ok(next_wave)
}

async fn fetch_project_version(
    version_id: &str,
    project_id: Option<&str>,
    what: &str,
    mismatch_subject: Option<&str>,
) -> Result<ModrinthVersion> {
    let version = client::get_version(version_id).await.map_err(|e| {
        LauncherError::Modrinth(format!(
            "Не удалось получить версию {version_id} {what}: {e:#}"
        ))
    })?;
    if let Some(project_id) = project_id {
        if version.project_id.as_str() != project_id {
            let subject = mismatch_subject
                .map(|subject| format!(" {subject}"))
                .unwrap_or_default();
            return Err(LauncherError::Modrinth(format!(
                "Версия {version_id}{subject} принадлежит моду {}, а не {project_id}",
                version.project_id
            ))
            .into());
        }
    }
    Ok(version)
}

pub(super) async fn resolve_dependency(
    ctx: &InstallContext,
    dependency: &DependencyRef,
    installed: &ModrinthManifest,
) -> Result<ModrinthVersion> {
    let Some(version_id) = &dependency.version_id else {
        return resolve_unpinned_dependency(ctx, dependency, installed).await;
    };

    let version = fetch_project_version(
        version_id,
        dependency.project_id.as_deref(),
        "зависимости мода",
        Some("зависимости"),
    )
    .await?;
    if let Err(error) = ensure_version_compatible(ctx, &version) {
        log_info!(
            "[modrinth] Закреплённая версия {version_id} зависимости {} несовместима с профилем, выбирается свежий релиз: {error:#}",
            version.project_id
        );
        return resolve_latest_version(ctx, &version.project_id).await;
    }
    Ok(version)
}

pub(super) async fn resolve_unpinned_dependency(
    ctx: &InstallContext,
    dependency: &DependencyRef,
    installed: &ModrinthManifest,
) -> Result<ModrinthVersion> {
    let project_id = dependency.project_id.as_deref().ok_or_else(|| {
        LauncherError::Modrinth("Зависимость мода без project_id и version_id".to_string())
    })?;
    let Some(entry) = installed.mods.get(project_id) else {
        log_info!("[modrinth] Зависимость {project_id}: не установлена, ставится свежий релиз");
        return resolve_latest_version(ctx, project_id).await;
    };
    let installed_version = match client::get_version(&entry.version_id).await {
        Ok(version) if version.project_id == *project_id => version,
        Ok(version) => {
            log_info!(
                "[modrinth] Зависимость {project_id}: версия {} из манифеста принадлежит моду {}, ставится свежий релиз",
                entry.version_id,
                version.project_id
            );
            return resolve_latest_version(ctx, project_id).await;
        }
        Err(e) => {
            log_info!(
                "[modrinth] Зависимость {project_id}: установленная версия {} недоступна ({e:#}), ставится свежий релиз",
                entry.version_id
            );
            return resolve_latest_version(ctx, project_id).await;
        }
    };
    if let Err(error) = ensure_version_compatible(ctx, &installed_version) {
        log_info!(
            "[modrinth] Зависимость {project_id}: установленная версия {} несовместима с профилем ({error:#}), ставится свежий релиз",
            entry.version_number
        );
        return resolve_latest_version(ctx, project_id).await;
    }
    log_info!(
        "[modrinth] Зависимость {project_id}: оставлена установленная версия {} ({})",
        entry.version_number,
        entry.version_id
    );
    Ok(installed_version)
}

pub(super) async fn resolve_latest_version(
    ctx: &InstallContext,
    project_id: &str,
) -> Result<ModrinthVersion> {
    let versions = client::get_project_versions(project_id, &ctx.loaders, &ctx.game_versions)
        .await
        .map_err(|e| {
            LauncherError::Modrinth(format!(
                "Не удалось получить версии мода {project_id}: {e:#}"
            ))
        })?;
    let version = pick_version(&versions).ok_or_else(|| {
        LauncherError::Modrinth(format!(
            "Для Minecraft {} и лоадера {:?} не найдено совместимых версий мода {}",
            ctx.game_versions.join(", "),
            ctx.loaders,
            project_id
        ))
    })?;
    Ok(version.clone())
}

pub(super) async fn resolve_pinned_version(
    ctx: &InstallContext,
    project_id: &str,
    version_id: &str,
) -> Result<ModrinthVersion> {
    let version = fetch_project_version(
        version_id,
        Some(project_id),
        &format!("мода {project_id}"),
        None,
    )
    .await?;
    ensure_version_compatible(ctx, &version)?;
    Ok(version)
}

pub(super) fn ensure_version_compatible(
    ctx: &InstallContext,
    version: &ModrinthVersion,
) -> Result<()> {
    let game_version_ok = ctx
        .game_versions
        .iter()
        .any(|gv| version.game_versions.contains(gv));
    let loader_ok = ctx.loaders.iter().any(|l| version.loaders.contains(l));
    if game_version_ok && loader_ok {
        return Ok(());
    }
    Err(LauncherError::Modrinth(format!(
        "Версия {} мода {} несовместима с Minecraft {} или лоадером {:?}",
        version.version_number,
        version.project_id,
        ctx.game_versions.join(", "),
        ctx.loaders
    ))
    .into())
}

pub(super) type ProjectDisplayInfo = HashMap<String, (String, Option<String>, Option<String>)>;

pub(super) async fn fetch_project_display_info(project_ids: &[String]) -> ProjectDisplayInfo {
    if project_ids.is_empty() {
        return HashMap::new();
    }
    match client::get_projects(project_ids).await {
        Ok(list) => list
            .into_iter()
            .map(|project| {
                (
                    project.id.clone(),
                    (
                        project.title.clone(),
                        project.icon_url.clone(),
                        project.slug,
                    ),
                )
            })
            .collect(),
        Err(e) => {
            log_err!(
                "[modrinth] Не удалось получить информацию проектов ({:?}): {}, будут использованы имена версий",
                project_ids,
                e
            );
            HashMap::new()
        }
    }
}

pub fn pick_version(versions: &[ModrinthVersion]) -> Option<&ModrinthVersion> {
    versions
        .iter()
        .filter(|v| v.version_type == "release")
        .max_by(|a, b| compare_version_recency(a, b))
        .or_else(|| versions.iter().max_by(|a, b| compare_version_recency(a, b)))
}

pub(super) fn compare_version_recency(
    a: &ModrinthVersion,
    b: &ModrinthVersion,
) -> std::cmp::Ordering {
    a.date_published
        .cmp(&b.date_published)
        .then_with(|| a.id.cmp(&b.id))
}

pub(super) fn primary_file(version: &ModrinthVersion) -> Result<&ModrinthFile> {
    version
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| version.files.first())
        .ok_or_else(|| {
            LauncherError::Modrinth(format!("Версия {} без файлов", version.version_number)).into()
        })
}

#[cfg(test)]
mod tests;
