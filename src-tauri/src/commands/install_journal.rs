use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::log_err;
use crate::state::config::ensure_project_selected;
use crate::utils::env_info::{ensure_safe_project_name, launcher_path};
use crate::utils::fs_ops::{remove_file_if_exists, write_json_atomic};
use crate::utils::tauri_err::CommandResult;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct InstallJournal {
    pub project: String,
    pub fingerprint: String,
    pub completed: Vec<String>,
}

fn journal_path(project: &str) -> Result<PathBuf> {
    ensure_safe_project_name(project)?;
    Ok(launcher_path(Some("manifest"))?.join(format!("install_journal_{project}.json")))
}

async fn read_journal(project: &str) -> Result<Option<InstallJournal>> {
    let path = journal_path(project)?;
    match tokio::fs::read_to_string(&path).await {
        Ok(content) => match serde_json::from_str(&content) {
            Ok(journal) => Ok(Some(journal)),
            Err(e) => {
                log_err!(
                    "Журнал установки {:?} повреждён, установка начнётся заново: {}",
                    path,
                    e
                );
                Ok(None)
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => {
            Err(e).with_context(|| format!("Не удалось прочитать журнал установки {:?}", path))
        }
    }
}

async fn write_journal(project: &str, journal: &InstallJournal) -> Result<()> {
    let path = journal_path(project)?;
    write_json_atomic(&path, journal, false, "журнал установки").await
}

fn completed_from_journal(
    journal: Option<InstallJournal>,
    project: &str,
    fingerprint: &str,
    plan: &[String],
) -> Vec<String> {
    let Some(journal) = journal else {
        return Vec::new();
    };
    if journal.project != project || journal.fingerprint != fingerprint {
        return Vec::new();
    }
    if journal.completed.is_empty() {
        return Vec::new();
    }
    if !journal
        .completed
        .iter()
        .all(|key| plan.iter().any(|step| step == key))
    {
        return Vec::new();
    }
    let mut completed: Vec<String> = Vec::new();
    for key in journal.completed {
        if !completed.contains(&key) {
            completed.push(key);
        }
    }
    completed
}

static JOURNAL_WRITE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn record_step(project: &str, fingerprint: &str, key: &str) -> Result<()> {
    let _guard = JOURNAL_WRITE_LOCK.lock().await;
    let fresh = InstallJournal {
        project: project.to_string(),
        fingerprint: fingerprint.to_string(),
        completed: Vec::new(),
    };
    let mut journal = match read_journal(project).await? {
        Some(existing) if existing.project == project && existing.fingerprint == fingerprint => {
            existing
        }
        _ => fresh,
    };
    if !journal.completed.iter().any(|step| step == key) {
        journal.completed.push(key.to_string());
    }
    write_journal(project, &journal).await
}

#[tauri::command]
pub async fn load_install_journal(
    project: String,
    fingerprint: String,
    plan: Vec<String>,
) -> CommandResult<Vec<String>> {
    ensure_project_selected(&project)?;
    let journal = match read_journal(&project).await {
        Ok(journal) => journal,
        Err(e) => {
            log_err!("Не удалось прочитать журнал установки: {}", e);
            None
        }
    };
    Ok(completed_from_journal(
        journal,
        &project,
        &fingerprint,
        &plan,
    ))
}

#[tauri::command]
pub async fn record_install_step(
    project: String,
    fingerprint: String,
    key: String,
) -> CommandResult<()> {
    ensure_project_selected(&project)?;
    record_step(&project, &fingerprint, &key).await?;
    Ok(())
}

#[tauri::command]
pub async fn clear_install_journal(project: String) -> CommandResult<()> {
    ensure_project_selected(&project)?;
    clear_journal(&project).await?;
    Ok(())
}

pub(crate) async fn clear_journal(project: &str) -> Result<()> {
    let _guard = JOURNAL_WRITE_LOCK.lock().await;
    let path = journal_path(project)?;
    remove_file_if_exists(&path)
        .await
        .with_context(|| format!("Не удалось удалить журнал установки {:?}", path))?;
    Ok(())
}

#[cfg(test)]
mod tests;
