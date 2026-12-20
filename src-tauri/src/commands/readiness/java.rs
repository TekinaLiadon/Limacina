use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::minecraft::vanilla::structs::VersionDetailsManifest;
use crate::state::dto::ProjectConfig;
use crate::utils::blocking;
use crate::utils::env_info::launcher_path;
use crate::utils::java::find_java;

use super::ReadinessNode;

pub(super) async fn check_java(project: &ProjectConfig) -> ReadinessNode {
    let configured_path = project.java_path.clone();
    let looked_up = blocking("Поиск Java", move || {
        find_java(configured_path).map(|path| {
            let is_file = path.is_file();
            (path, is_file)
        })
    })
    .await;
    match looked_up {
        Ok(Ok((_, true))) => {}
        Ok(Ok((path, false))) => {
            return ReadinessNode::not_ready(format!(
                "Исполняемый файл Java не найден: {}",
                path.display()
            ))
        }
        Ok(Err(e)) => return ReadinessNode::not_ready(format!("Java не найдена: {e}")),
        Err(e) => return ReadinessNode::not_ready(format!("Java не найдена: {e}")),
    }
    match read_cached_version_manifest(&project.mc_version).await {
        Ok(Some(manifest)) => check_java_major(project, &manifest),
        Ok(None) => ReadinessNode::ready(),
        Err(e) => ReadinessNode::error(format!("Не удалось прочитать манифест версии: {e:#}")),
    }
}

pub(super) fn check_java_major(
    project: &ProjectConfig,
    manifest: &VersionDetailsManifest,
) -> ReadinessNode {
    let Some(required) = manifest
        .java_version
        .as_ref()
        .map(|java| java.major_version)
    else {
        return ReadinessNode::ready();
    };
    match project.java_version {
        Some(installed) if installed != required => {
            ReadinessNode::not_ready(format!("Нужна Java {required}"))
        }
        _ => ReadinessNode::ready(),
    }
}

pub(super) fn version_manifest_path(mc_version: &str) -> Result<PathBuf> {
    Ok(launcher_path(None)?
        .join("manifest")
        .join(format!("{mc_version}.json")))
}

pub(super) async fn read_cached_version_manifest(
    mc_version: &str,
) -> Result<Option<VersionDetailsManifest>> {
    let path = version_manifest_path(mc_version)?;
    let content = match tokio::fs::read_to_string(&path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(e).with_context(|| format!("Не удалось прочитать кэш манифеста {path:?}"))
        }
    };
    let manifest = serde_json::from_str(&content)
        .with_context(|| format!("Некорректный кэш манифеста {path:?}"))?;
    Ok(Some(manifest))
}
