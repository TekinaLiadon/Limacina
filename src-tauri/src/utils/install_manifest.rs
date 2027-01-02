use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use anyhow::Result;
use tokio::sync::Mutex;

use crate::log_err;
use crate::utils::env_info::launcher_path;
use crate::utils::errors::LauncherError;

#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct InstallManifest {
    pub files: HashMap<String, String>,
}

static MANIFEST_LOCKS: LazyLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) async fn manifest_lock(project_name: &str) -> Arc<Mutex<()>> {
    MANIFEST_LOCKS
        .lock()
        .await
        .entry(project_name.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

fn manifest_path(project_name: &str) -> Result<PathBuf> {
    Ok(launcher_path(None)?
        .join("manifest")
        .join(format!("installed_{}.json", project_name)))
}

pub async fn load_install_manifest(project_name: &str) -> Result<InstallManifest> {
    let path = manifest_path(project_name)?;
    if !path.exists() {
        return Ok(InstallManifest::default());
    }
    let content = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| LauncherError::DiskIo(format!("Не удалось прочитать {path:?}: {e:#}")))?;
    match serde_json::from_str::<InstallManifest>(&content) {
        Ok(manifest) => Ok(manifest),
        Err(e) => {
            log_err!(
                "Манифест установленных файлов {path:?} повреждён ({e}), перестраивается с нуля"
            );
            Ok(InstallManifest::default())
        }
    }
}

pub async fn save_install_manifest(project_name: &str, manifest: &InstallManifest) -> Result<()> {
    let path = manifest_path(project_name)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| {
            LauncherError::DiskIo(format!(
                "Не удалось создать директорию для {parent:?}: {e:#}"
            ))
        })?;
    }
    let content = serde_json::to_string_pretty(manifest).map_err(|e| {
        LauncherError::ManifestParse(format!(
            "Не удалось сериализовать манифест установки: {e:#}"
        ))
    })?;
    crate::utils::download_file::write_atomic(&path, content.as_bytes()).await?;
    Ok(())
}

pub fn merge_installed(manifest: &mut InstallManifest, rel_path: &str, hash: &str) {
    manifest
        .files
        .insert(rel_path.to_string(), hash.to_string());
}

#[cfg(test)]
mod tests;
