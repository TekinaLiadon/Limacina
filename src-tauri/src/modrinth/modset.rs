use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use super::client;
use super::install::{
    cleanup_mods_outside_set, install_project, sync_installed_from_scan_full, InstallContext,
};
use crate::log_info;
use crate::utils::download_file::write_atomic;
use crate::utils::errors::LauncherError;

pub const MODSET_FORMAT_VERSION: u32 = 1;
pub const MODSET_MAX_BYTES: usize = 1_048_576;
pub const MODSET_MAX_ENTRIES: usize = 500;
pub const MODSET_SOURCE: &str = "modrinth";

const MODSET_EXTENSION: &str = ".limmods.json";
const RESERVED_MANIFEST_FILENAME: &str = "modrinth.json";
const MODRINTH_ID_MAX_LEN: usize = 128;

pub fn ensure_modrinth_id(id: &str, label: &str) -> Result<()> {
    let valid = !id.is_empty()
        && id.len() <= MODRINTH_ID_MAX_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if valid {
        return Ok(());
    }
    bail!(LauncherError::InvalidInput(format!(
        "Некорректный идентификатор {label}: {id}"
    )))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModsetRecord {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
}

#[derive(Debug, Serialize)]
struct ModsetFile {
    format_version: u32,
    mods: Vec<ModsetRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModsetStatus {
    Ready,
    Skipped,
    Installed,
    AlreadyInstalled,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModsetEntry {
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    pub status: ModsetStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ModsetUnresolved {
    pub filename: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct ModsetRemovalFailure {
    pub filename: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct ModsetImportOutcome {
    pub entries: Vec<ModsetEntry>,
    pub removed: Vec<String>,
    pub failed_removals: Vec<ModsetRemovalFailure>,
    pub cleanup_requested: bool,
    pub cleanup_skipped: bool,
}

pub struct ParsedModset {
    pub format_version: u32,
    pub entries: Vec<ModsetEntry>,
}

pub fn parse_modset(content: &str) -> Result<ParsedModset> {
    if content.len() > MODSET_MAX_BYTES {
        bail!(LauncherError::InvalidInput(format!(
            "Файл набора модов слишком большой: {} байт, максимум {MODSET_MAX_BYTES}",
            content.len()
        )));
    }
    let value: serde_json::Value = serde_json::from_str(content).map_err(|e| {
        LauncherError::InvalidInput(format!(
            "Файл набора модов не является корректным JSON: {e}"
        ))
    })?;
    let object = value.as_object().ok_or_else(|| {
        LauncherError::InvalidInput("Файл набора модов должен содержать JSON-объект".to_string())
    })?;
    let format_version = object.get("format_version").ok_or_else(|| {
        LauncherError::InvalidInput(
            "В файле набора модов отсутствует версия формата format_version".to_string(),
        )
    })?;
    let format_version = format_version.as_u64().ok_or_else(|| {
        LauncherError::InvalidInput(
            "Версия формата в файле набора модов должна быть целым числом".to_string(),
        )
    })?;
    if format_version != u64::from(MODSET_FORMAT_VERSION) {
        bail!(LauncherError::InvalidInput(format!(
            "Неизвестная версия формата набора модов: {format_version}, обновите лаунчер"
        )));
    }
    let mods = object.get("mods").ok_or_else(|| {
        LauncherError::InvalidInput(
            "В файле набора модов отсутствует список модов mods".to_string(),
        )
    })?;
    let mods = mods.as_array().ok_or_else(|| {
        LauncherError::InvalidInput(
            "Список mods в файле набора модов должен быть массивом".to_string(),
        )
    })?;
    if mods.len() > MODSET_MAX_ENTRIES {
        bail!(LauncherError::InvalidInput(format!(
            "Файл набора модов содержит слишком много записей: {}, максимум {MODSET_MAX_ENTRIES}",
            mods.len()
        )));
    }
    let entries = parse_entries(mods);
    Ok(ParsedModset {
        format_version: MODSET_FORMAT_VERSION,
        entries,
    })
}

pub fn serialize_modset(mods: &[ModsetRecord]) -> Result<Vec<u8>> {
    let file = ModsetFile {
        format_version: MODSET_FORMAT_VERSION,
        mods: mods.to_vec(),
    };
    serde_json::to_vec_pretty(&file).context("Не удалось сериализовать файл набора модов")
}

fn parse_entries(mods: &[serde_json::Value]) -> Vec<ModsetEntry> {
    let mut entries: Vec<ModsetEntry> = Vec::with_capacity(mods.len());
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    for value in mods {
        let entry = match serde_json::from_value::<ModsetRecord>(value.clone()) {
            Ok(record) => validate_entry(record),
            Err(e) => skipped_entry(format!("Не удалось разобрать запись мода: {e}")),
        };
        match dedup_key(&entry) {
            Some(key) => {
                if let Some(&index) = index_by_key.get(&key) {
                    entries[index] = entry;
                } else {
                    index_by_key.insert(key, entries.len());
                    entries.push(entry);
                }
            }
            None => entries.push(entry),
        }
    }
    entries
}

fn validate_entry(record: ModsetRecord) -> ModsetEntry {
    let (status, message) = if record.source != MODSET_SOURCE {
        (
            ModsetStatus::Skipped,
            Some(format!("Неизвестный источник мода: \"{}\"", record.source)),
        )
    } else if record.project_id.is_none() && record.slug.is_none() {
        (
            ModsetStatus::Skipped,
            Some("В записи мода не указаны project_id и slug".to_string()),
        )
    } else if let Some(message) = invalid_id_message(&record) {
        (ModsetStatus::Skipped, Some(message))
    } else {
        (ModsetStatus::Ready, None)
    };
    entry(record, status, message)
}

fn invalid_id_message(record: &ModsetRecord) -> Option<String> {
    for (label, value) in [
        ("мода", record.project_id.as_deref()),
        ("мода", record.slug.as_deref()),
        ("версии", record.version_id.as_deref()),
    ] {
        let Some(value) = value else {
            continue;
        };
        if let Err(e) = ensure_modrinth_id(value, label) {
            return Some(e.to_string());
        }
    }
    None
}

fn dedup_key(record: &ModsetEntry) -> Option<String> {
    if let Some(id) = &record.project_id {
        return Some(id.clone());
    }
    record.slug.as_ref().map(|slug| slug.to_lowercase())
}

fn entry(record: ModsetRecord, status: ModsetStatus, message: Option<String>) -> ModsetEntry {
    ModsetEntry {
        source: record.source,
        project_id: record.project_id,
        slug: record.slug,
        version_id: record.version_id,
        version_number: record.version_number,
        title: record.title,
        filename: record.filename,
        status,
        message,
    }
}

fn skipped_entry(message: String) -> ModsetEntry {
    entry(
        ModsetRecord::default(),
        ModsetStatus::Skipped,
        Some(message),
    )
}

pub async fn export_prepare(
    ctx: &InstallContext,
) -> Result<(Vec<ModsetRecord>, Vec<ModsetUnresolved>)> {
    let (manifest, local_hashes) = sync_installed_from_scan_full(ctx).await?;

    let mut mods: Vec<ModsetRecord> = manifest
        .mods
        .values()
        .map(|record| ModsetRecord {
            source: MODSET_SOURCE.to_string(),
            project_id: Some(record.project_id.clone()),
            slug: record.slug.clone(),
            version_id: Some(record.version_id.clone()),
            version_number: Some(record.version_number.clone()),
            title: Some(record.title.clone()),
            filename: Some(record.filename.clone()),
        })
        .collect();
    mods.sort_by_key(|record| record.title.as_deref().unwrap_or_default().to_lowercase());

    let bound_hashes: HashSet<&str> = manifest
        .mods
        .values()
        .map(|record| record.sha1.as_str())
        .collect();
    let mut files: Vec<(&String, &String)> = local_hashes.iter().collect();
    files.sort();
    let mut unresolved: Vec<ModsetUnresolved> = Vec::new();
    for (filename, hash) in files {
        if bound_hashes.contains(hash.as_str()) {
            continue;
        }
        let reason = if manifest.known_hashes.iter().any(|known| known == hash) {
            "Файл дублирует уже установленный мод другой версией".to_string()
        } else {
            format!(
                "Не удалось привязать к Modrinth: мод не найден для Minecraft {} и лоадера {:?}, либо недоступна сеть",
                ctx.game_versions.join(", "),
                ctx.loaders
            )
        };
        unresolved.push(ModsetUnresolved {
            filename: filename.clone(),
            reason,
        });
    }
    Ok((mods, unresolved))
}

pub async fn export_save(path: &str, mods: &[ModsetRecord]) -> Result<()> {
    let dest = Path::new(path);
    if !dest.is_absolute() {
        bail!(LauncherError::InvalidInput(format!(
            "Путь сохранения набора модов должен быть абсолютным: {path}"
        )));
    }
    let name = dest
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            LauncherError::InvalidInput(format!(
                "Не удалось определить имя файла набора модов: {path}"
            ))
        })?;
    if name == RESERVED_MANIFEST_FILENAME {
        bail!(LauncherError::InvalidInput(
            "Имя \"modrinth.json\" зарезервировано для внутреннего манифеста лаунчера, выберите другое имя файла набора"
                .to_string(),
        ));
    }
    for record in mods {
        if record.source != MODSET_SOURCE {
            bail!(LauncherError::InvalidInput(format!(
                "Запись набора имеет неизвестный источник: \"{}\"",
                record.source
            )));
        }
        if let Some(id) = &record.project_id {
            ensure_modrinth_id(id, "мода")?;
        }
        if let Some(slug) = &record.slug {
            ensure_modrinth_id(slug, "мода")?;
        }
        if let Some(version_id) = &record.version_id {
            ensure_modrinth_id(version_id, "версии")?;
        }
    }
    let target = with_modset_extension(dest, name);
    let bytes = serialize_modset(mods)?;
    write_atomic(&target, &bytes)
        .await
        .with_context(|| format!("Не удалось сохранить файл набора модов {target:?}"))?;
    log_info!(
        "[modrinth] Набор модов сохранён: {target:?} ({} записей)",
        mods.len()
    );
    Ok(())
}

fn with_modset_extension(dest: &Path, name: &str) -> PathBuf {
    if name.to_lowercase().ends_with(MODSET_EXTENSION) {
        return dest.to_path_buf();
    }
    dest.with_file_name(format!("{name}{MODSET_EXTENSION}"))
}

pub async fn import_apply(
    ctx: &InstallContext,
    content: &str,
    remove_missing: bool,
) -> Result<ModsetImportOutcome> {
    let parsed = parse_modset(content)?;
    let set_project_ids: HashSet<String> = parsed
        .entries
        .iter()
        .filter(|entry| entry.status == ModsetStatus::Ready)
        .filter_map(|entry| entry.project_id.clone())
        .collect();
    let ready_count = parsed
        .entries
        .iter()
        .filter(|entry| entry.status == ModsetStatus::Ready)
        .count();

    let mut entries = Vec::with_capacity(parsed.entries.len());
    let mut resolved_ids: HashSet<String> = HashSet::new();
    for entry in parsed.entries {
        if entry.status != ModsetStatus::Ready {
            entries.push(entry);
            continue;
        }
        let (entry, resolved) = apply_entry(ctx, entry).await;
        resolved_ids.extend(resolved);
        entries.push(entry);
    }

    let has_failures = entries
        .iter()
        .any(|entry| entry.status == ModsetStatus::Failed);
    let cleanup_skipped = remove_missing && (ready_count == 0 || has_failures);
    if cleanup_skipped {
        log_info!(
            "[modrinth] Очистка папки модов пропущена: набор не содержит записей к установке или установлен не полностью, лишние файлы не тронуты"
        );
    }
    if !remove_missing || cleanup_skipped {
        return Ok(ModsetImportOutcome {
            entries,
            cleanup_requested: remove_missing,
            cleanup_skipped,
            ..ModsetImportOutcome::default()
        });
    }

    let mut keep_project_ids = set_project_ids;
    keep_project_ids.extend(resolved_ids);
    let cleanup = cleanup_mods_outside_set(ctx, &keep_project_ids).await?;
    Ok(ModsetImportOutcome {
        entries,
        removed: cleanup.removed,
        failed_removals: cleanup
            .failed
            .into_iter()
            .map(|(filename, reason)| ModsetRemovalFailure { filename, reason })
            .collect(),
        cleanup_requested: true,
        cleanup_skipped,
    })
}

async fn apply_entry(ctx: &InstallContext, mut entry: ModsetEntry) -> (ModsetEntry, Vec<String>) {
    let project_id = match (&entry.project_id, &entry.slug) {
        (Some(id), _) => id.clone(),
        (None, Some(slug)) => match client::get_project(slug).await {
            Ok(project) => project.id,
            Err(e) => {
                entry.status = ModsetStatus::Failed;
                entry.message = Some(format!(
                    "Не удалось найти мод \"{slug}\" на Modrinth: {e:#}"
                ));
                return (entry, Vec::new());
            }
        },
        (None, None) => {
            entry.status = ModsetStatus::Skipped;
            entry.message = Some("В записи мода не указаны project_id и slug".to_string());
            return (entry, Vec::new());
        }
    };
    match install_project(ctx, &project_id, entry.version_id.as_deref()).await {
        Ok(report) => {
            if report.installed.is_empty() {
                entry.status = ModsetStatus::AlreadyInstalled;
            } else {
                entry.status = ModsetStatus::Installed;
                if !report.skipped.is_empty() {
                    entry.message = Some(format!(
                        "Установлено {}, пропущено {}",
                        report.installed.len(),
                        report.skipped.len()
                    ));
                }
            }
            (entry, report.resolved)
        }
        Err(e) => {
            entry.status = ModsetStatus::Failed;
            entry.message = Some(format!("{e:#}"));
            (entry, Vec::new())
        }
    }
}

#[cfg(test)]
mod tests;
