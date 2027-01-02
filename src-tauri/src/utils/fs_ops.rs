use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::log_err;
use crate::utils::download_file::write_atomic;

pub async fn ensure_parent_dir(path: &Path) -> Result<()> {
    ensure_parent_dir_with(path, "каталог").await
}

pub async fn ensure_parent_dir_with(path: &Path, what: &str) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    tokio::fs::create_dir_all(parent)
        .await
        .with_context(|| format!("Не удалось создать {what} {parent:?}"))?;
    Ok(())
}

pub fn ensure_parent_dir_sync(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    std::fs::create_dir_all(parent)
        .with_context(|| format!("Не удалось создать каталог {parent:?}"))?;
    Ok(())
}

pub async fn write_json_atomic<T: Serialize>(
    path: &Path,
    value: &T,
    pretty: bool,
    what: &str,
) -> Result<()> {
    ensure_parent_dir(path).await?;
    let content = if pretty {
        serde_json::to_string_pretty(value)
    } else {
        serde_json::to_string(value)
    }
    .with_context(|| format!("Не удалось сериализовать {what}"))?;
    write_atomic(path, content.as_bytes())
        .await
        .with_context(|| format!("Не удалось записать {what} {path:?}"))
}

async fn remove_if_exists(
    removal: impl std::future::Future<Output = std::io::Result<()>>,
) -> Result<()> {
    match removal.await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub async fn remove_file_if_exists(path: &Path) -> Result<()> {
    remove_if_exists(tokio::fs::remove_file(path)).await
}

pub async fn remove_dir_if_exists(path: &Path) -> Result<()> {
    remove_if_exists(tokio::fs::remove_dir_all(path)).await
}

pub async fn remove_file_best_effort(path: &Path, what: &str) {
    if let Err(e) = remove_if_exists(tokio::fs::remove_file(path)).await {
        log_err!("{what} {path:?}: {e}");
    }
}

pub fn is_not_found_error(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<std::io::Error>())
        .any(|io| io.kind() == std::io::ErrorKind::NotFound)
}

pub async fn list_dir_entries(dir: &Path) -> Result<Vec<tokio::fs::DirEntry>> {
    let mut entries = tokio::fs::read_dir(dir).await?;
    let mut result = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        result.push(entry);
    }
    Ok(result)
}

pub async fn list_dir_entries_recursive(dir: &Path) -> Result<Vec<tokio::fs::DirEntry>> {
    let mut result = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let mut entries = match tokio::fs::read_dir(&current).await {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                return Err(anyhow::Error::new(e).context(format!("{current:?}")));
            }
        };
        loop {
            let entry = match entries.next_entry().await {
                Ok(Some(entry)) => entry,
                Ok(None) => break,
                Err(e) => return Err(e.into()),
            };
            match entry.file_type().await {
                Ok(file_type) if file_type.is_dir() => stack.push(entry.path()),
                Ok(file_type) if file_type.is_file() => result.push(entry),
                Ok(_) => {}
                Err(_) => result.push(entry),
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
