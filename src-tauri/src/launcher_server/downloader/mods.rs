use crate::log_err;
use crate::log_info;
use crate::state::dto::ProjectConfig;
use crate::utils::download_file::sha1_matches;
use crate::utils::env_info::is_safe_relative_path;
use crate::utils::fs_ops::{is_not_found_error, list_dir_entries, remove_file_if_exists};
use crate::utils::step_events::StepHandle;
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::auth::ApiContext;
use super::files::{download_and_verify, OPTIONAL_MODS_SOURCE};
use super::list::fetch_hash_map;

enum OptionalAction {
    ToCache,
    FromCache,
    Download,
}

async fn purge_stale_cache(cache_dir: &Path, server_files: &HashMap<String, String>) {
    let entries = match list_dir_entries(cache_dir).await {
        Ok(entries) => entries,
        Err(e) if is_not_found_error(&e) => return,
        Err(e) => {
            log_err!(
                "[optional-mods] Не удалось открыть папку кеша {:?}: {}",
                cache_dir,
                e
            );
            return;
        }
    };
    for entry in entries {
        let is_file = match entry.file_type().await {
            Ok(file_type) => file_type.is_file(),
            Err(e) => {
                log_err!(
                    "[optional-mods] Не удалось определить тип записи {:?}: {}",
                    entry.path(),
                    e
                );
                continue;
            }
        };
        if !is_file {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if server_files.contains_key(&name) {
            continue;
        }
        log_info!("[optional-mods] Удаление осиротевшего файла кеша: {}", name);
        if let Err(e) = tokio::fs::remove_file(entry.path()).await {
            log_err!(
                "[optional-mods] Не удалось удалить осиротевший файл кеша {}: {}",
                name,
                e
            );
        }
    }
}

async fn apply_optional_action(
    ctx: &ApiContext,
    mods_dir: &Path,
    cache_dir: &Path,
    name: &str,
    hash: &str,
    action: &OptionalAction,
) -> Result<()> {
    let mods_path = mods_dir.join(name);
    let cache_path = cache_dir.join(name);
    match action {
        OptionalAction::ToCache => {
            tokio::fs::create_dir_all(cache_dir)
                .await
                .with_context(|| {
                    format!("Не удалось создать папку кеша необязательных модов {cache_dir:?}")
                })?;
            remove_file_if_exists(&cache_path).await.with_context(|| {
                format!(
                    "Не удалось удалить старую копию кеша {}",
                    cache_path.display()
                )
            })?;
            tokio::fs::rename(&mods_path, &cache_path)
                .await
                .with_context(|| {
                    format!(
                        "Не удалось переместить выключенный мод {} в кеш",
                        mods_path.display()
                    )
                })?;
            log_info!("[optional-mods] Выключенный мод перемещён в кеш: {}", name);
        }
        OptionalAction::FromCache => {
            remove_file_if_exists(&mods_path).await.with_context(|| {
                format!("Не удалось удалить устаревший мод {}", mods_path.display())
            })?;
            tokio::fs::rename(&cache_path, &mods_path)
                .await
                .with_context(|| {
                    format!(
                        "Не удалось переместить включённый мод из кеша {}",
                        cache_path.display()
                    )
                })?;
            log_info!("[optional-mods] Включённый мод перемещён из кеша: {}", name);
        }
        OptionalAction::Download => {
            let key = format!("optional-mods/{name}");
            log_info!("[optional-mods] Докачка необязательного мода: {}", name);
            download_and_verify(&ctx.client, &mods_path, &key, &ctx.server_url, Some(hash))
                .await
                .with_context(|| format!("Не удалось скачать необязательный мод {name}"))?;
            log_info!("[optional-mods] Необязательный мод скачан: {}", name);
        }
    }
    Ok(())
}

pub(crate) async fn sync_optional_mods(
    ctx: &ApiContext,
    project: &ProjectConfig,
    mods_dir: &Path,
    cache_dir: &Path,
    mandatory_names: &HashSet<String>,
) -> Result<HashSet<String>> {
    let list = fetch_hash_map(
        &ctx.client,
        &ctx.server_url,
        &project.project_name,
        &OPTIONAL_MODS_SOURCE,
    )
    .await?;

    if list.is_empty() {
        log_info!(
            "[optional-mods] Сервер не передал необязательных модов — синк пропущен, локальные данные не тронуты"
        );
        return Ok(HashSet::new());
    }

    let mut server_files: HashMap<String, String> = HashMap::new();
    for (key, hash) in &list {
        if !is_safe_relative_path(key) {
            log_err!(
                "[optional-mods] Отклонён небезопасный путь от сервера: {}",
                key
            );
            continue;
        }
        let Some(name) = key.strip_prefix("optional-mods/") else {
            log_err!(
                "[optional-mods] Неожиданный ключ списка без префикса optional-mods/: {}",
                key
            );
            continue;
        };
        server_files.insert(name.to_string(), hash.clone());
    }

    if server_files.is_empty() {
        log_err!(
            "[optional-mods] Сервер передал список без валидных необязательных модов — синк пропущен, локальные данные не тронуты"
        );
        return Ok(HashSet::new());
    }

    let enabled: HashSet<String> = project
        .optional_mods
        .iter()
        .filter(|key| list.contains_key(*key))
        .filter_map(|key| key.strip_prefix("optional-mods/"))
        .filter(|name| server_files.contains_key(*name))
        .map(str::to_string)
        .collect();
    let protected: HashSet<String> = enabled.difference(mandatory_names).cloned().collect();

    purge_stale_cache(cache_dir, &server_files).await;

    let mut actions: Vec<(String, String, OptionalAction)> = Vec::new();
    for (name, hash) in &server_files {
        if mandatory_names.contains(name) {
            log_info!(
                "[optional-mods] Необязательный мод {} совпадает по имени с обязательным — пропущен без перемещений и докачки",
                name
            );
            continue;
        }
        let mods_path = mods_dir.join(name);
        let cache_path = cache_dir.join(name);
        if enabled.contains(name) {
            let mods_fresh = sha1_matches(&mods_path, hash).await;
            if mods_fresh {
                continue;
            }
            let cache_fresh = sha1_matches(&cache_path, hash).await;
            let action = if cache_fresh {
                OptionalAction::FromCache
            } else {
                OptionalAction::Download
            };
            actions.push((name.clone(), hash.clone(), action));
        } else if mods_path.exists() {
            actions.push((name.clone(), hash.clone(), OptionalAction::ToCache));
        }
    }

    let step = StepHandle::start(
        OPTIONAL_MODS_SOURCE.download_step_id,
        OPTIONAL_MODS_SOURCE.download_step_label,
    );
    log_info!(
        "{} Запланировано операций: {}",
        OPTIONAL_MODS_SOURCE.log_prefix,
        actions.len()
    );
    step.set_total(actions.len() as u64);

    let mut errors: Vec<String> = Vec::new();
    for (name, hash, action) in &actions {
        if let Err(e) = apply_optional_action(ctx, mods_dir, cache_dir, name, hash, action).await {
            log_err!("{} {}", OPTIONAL_MODS_SOURCE.log_prefix, e);
            errors.push(format!("{name}: {e:#}"));
        }
        step.inc();
    }

    if errors.is_empty() {
        step.finish(actions.is_empty());
    } else {
        let summary = format!(
            "Не удалось синхронизировать необязательные моды: {} из {}, первая причина: {}",
            errors.len(),
            actions.len(),
            errors[0]
        );
        log_err!("{} {}", OPTIONAL_MODS_SOURCE.log_prefix, summary);
        step.fail(summary.clone());
    }
    Ok(protected)
}

#[cfg(test)]
mod tests;
