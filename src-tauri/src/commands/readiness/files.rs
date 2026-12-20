use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::minecraft::mod_loader::config::loader_version_jar_name;
use crate::minecraft::mod_loader::fabric::{
    manifest::transform_fabric_manifest, structs::FabricManifest,
};
use crate::minecraft::mod_loader::forge::manifest::{FORGE_MANIFEST_PREFIX, FORGE_MAVEN_BASE};
use crate::minecraft::mod_loader::manifest::{
    loader_libraries, loader_manifest_path, Manifest as InstallerManifest,
};
use crate::minecraft::mod_loader::neoforge::manifest::{
    NEOFORGE_MANIFEST_PREFIX, NEOFORGE_MAVEN_BASE,
};
use crate::minecraft::mod_loader::utils::library_rel_path;
use crate::minecraft::vanilla::download::{collect_install_targets, collect_natives_to_extract};
use crate::minecraft::vanilla::structs::VersionDetailsManifest;
use crate::state::dto::{ModLoader, ProjectConfig};
use crate::utils::env_info::launcher_path;

use super::java::read_cached_version_manifest;
use super::ReadinessNode;

pub(super) async fn check_files(project: &ProjectConfig) -> ReadinessNode {
    let manifest = match read_cached_version_manifest(&project.mc_version).await {
        Ok(Some(manifest)) => manifest,
        Ok(None) => return ReadinessNode::not_ready("Файлы не установлены".to_string()),
        Err(e) => {
            return ReadinessNode::error(format!("Не удалось прочитать манифест версии: {e:#}"))
        }
    };
    let base = match launcher_path(Some(&project.project_name)) {
        Ok(base) => base,
        Err(e) => {
            return ReadinessNode::error(format!("Не удалось определить папку проекта: {e:#}"))
        }
    };
    match missing_vanilla_files(&base, &manifest).await {
        Ok(None) => {}
        Ok(Some(reason)) => return ReadinessNode::not_ready(reason),
        Err(e) => return ReadinessNode::error(format!("Не удалось проверить файлы игры: {e:#}")),
    }
    if project.mod_loader != ModLoader::Vanilla {
        match missing_loader_files(project, &base).await {
            Ok(None) => {}
            Ok(Some(reason)) => return ReadinessNode::not_ready(reason),
            Err(e) => {
                return ReadinessNode::error(format!(
                    "Не удалось проверить файлы загрузчика: {e:#}"
                ))
            }
        }
    }
    ReadinessNode::ready()
}

pub(super) async fn missing_vanilla_files(
    base: &Path,
    manifest: &VersionDetailsManifest,
) -> Result<Option<String>> {
    let targets = collect_install_targets(manifest)?;
    let mut expected: BTreeMap<PathBuf, Option<u64>> = BTreeMap::new();
    expected.insert(
        targets.client.rel_path,
        Some(manifest.downloads.client.size),
    );
    expected.insert(
        targets.asset_index.rel_path,
        Some(manifest.asset_index.size),
    );
    for target in targets.libraries {
        expected.entry(target.rel_path).or_insert(None);
    }
    for (rel_path, _) in collect_natives_to_extract(manifest)? {
        expected.entry(rel_path).or_insert(None);
    }
    let sizes = library_sizes(manifest);
    for (rel_path, size) in expected.iter_mut() {
        if size.is_none() {
            *size = sizes.get(rel_path).copied();
        }
    }
    check_expected_files(base, &expected).await
}

pub(super) fn library_sizes(manifest: &VersionDetailsManifest) -> BTreeMap<PathBuf, u64> {
    let mut sizes = BTreeMap::new();
    for library in &manifest.libraries {
        let Some(downloads) = &library.downloads else {
            continue;
        };
        if let Some(artifact) = &downloads.artifact {
            sizes.insert(
                PathBuf::from("libraries").join(&artifact.path),
                artifact.size,
            );
        }
        if let Some(classifiers) = &downloads.classifiers {
            for artifact in classifiers.values() {
                sizes.insert(
                    PathBuf::from("libraries").join(&artifact.path),
                    artifact.size,
                );
            }
        }
    }
    sizes
}

pub(super) async fn check_expected_files(
    base: &Path,
    expected: &BTreeMap<PathBuf, Option<u64>>,
) -> Result<Option<String>> {
    for (rel_path, expected_size) in expected {
        let path = base.join(rel_path);
        let metadata = match tokio::fs::metadata(&path).await {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Some(format!("Отсутствует файл: {}", rel_path.display())))
            }
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("Не удалось прочитать файл {}", rel_path.display()))
            }
        };
        if let Some(expected_size) = expected_size {
            if metadata.len() != *expected_size {
                return Ok(Some(format!(
                    "Размер файла не совпадает: {} (ожидалось {} байт, найдено {})",
                    rel_path.display(),
                    expected_size,
                    metadata.len()
                )));
            }
        }
    }
    Ok(None)
}

pub(super) async fn missing_loader_files(
    project: &ProjectConfig,
    base: &Path,
) -> Result<Option<String>> {
    let Some(loader_version) = project.loader_version.as_deref() else {
        return Ok(Some("Загрузчик не выбран".to_string()));
    };
    match project.mod_loader {
        ModLoader::Vanilla => Ok(None),
        ModLoader::Fabric => check_fabric_loader(project, base, loader_version).await,
        ModLoader::Forge => {
            check_installer_loader(
                base,
                FORGE_MANIFEST_PREFIX,
                FORGE_MAVEN_BASE,
                project,
                loader_version,
            )
            .await
        }
        ModLoader::NeoForge => {
            check_installer_loader(
                base,
                NEOFORGE_MANIFEST_PREFIX,
                NEOFORGE_MAVEN_BASE,
                project,
                loader_version,
            )
            .await
        }
    }
}

pub(super) async fn check_fabric_loader(
    project: &ProjectConfig,
    base: &Path,
    loader_version: &str,
) -> Result<Option<String>> {
    let manifest_path = launcher_path(None)?
        .join("manifest")
        .join(format!("fabric_{}.json", project.mc_version));
    let content = match tokio::fs::read_to_string(&manifest_path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Some(format!(
                "Манифест загрузчика не найден: {}",
                manifest_path.display()
            )))
        }
        Err(e) => {
            return Err(e).with_context(|| {
                format!("Не удалось прочитать манифест загрузчика {manifest_path:?}")
            })
        }
    };
    let manifests: Vec<FabricManifest> = match serde_json::from_str(&content) {
        Ok(manifests) => manifests,
        Err(e) => {
            return Ok(Some(format!(
                "Манифест загрузчика повреждён: {} ({e})",
                manifest_path.display()
            )))
        }
    };
    let versions = transform_fabric_manifest(manifests)?;
    let Some(version) = versions.iter().find(|item| item.id == loader_version) else {
        return Ok(Some(format!(
            "Версия загрузчика Fabric не найдена в кэше: {loader_version}"
        )));
    };
    if let Some(reason) =
        missing_file_reason(&base.join(loader_version_jar_name(loader_version))).await
    {
        return Ok(Some(reason));
    }
    for library in &version.library {
        let rel_path = library_rel_path(library)?;
        let path = base.join("libraries").join(&rel_path);
        let metadata = match tokio::fs::metadata(&path).await {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Some(format!("Отсутствует файл: {}", rel_path.display())))
            }
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("Не удалось прочитать файл {}", rel_path.display()))
            }
        };
        if library.size > 1 && metadata.len() != library.size as u64 {
            return Ok(Some(format!(
                "Размер файла не совпадает: {} (ожидалось {} байт, найдено {})",
                rel_path.display(),
                library.size,
                metadata.len()
            )));
        }
    }
    Ok(None)
}

pub(super) async fn missing_file_reason(path: &Path) -> Option<String> {
    let is_file = tokio::fs::metadata(path)
        .await
        .map(|metadata| metadata.is_file())
        .unwrap_or(false);
    if is_file {
        return None;
    }
    Some(format!("Отсутствует файл: {}", path.display()))
}

pub(super) async fn check_installer_loader(
    base: &Path,
    prefix: &str,
    maven_base: &str,
    project: &ProjectConfig,
    loader_version: &str,
) -> Result<Option<String>> {
    let manifest_path = loader_manifest_path(prefix, loader_version)?;
    let content = match tokio::fs::read_to_string(&manifest_path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Some(format!(
                "Манифест загрузчика не найден: {}",
                manifest_path.display()
            )))
        }
        Err(e) => {
            return Err(e).with_context(|| {
                format!("Не удалось прочитать манифест загрузчика {manifest_path:?}")
            })
        }
    };
    let manifest: InstallerManifest = match serde_json::from_str(&content) {
        Ok(manifest) => manifest,
        Err(e) => {
            return Ok(Some(format!(
                "Манифест загрузчика повреждён: {} ({e})",
                manifest_path.display()
            )))
        }
    };
    let version_id = format!("{}-{}", project.mc_version, loader_version);
    if let Some(reason) =
        missing_file_reason(&base.join(loader_version_jar_name(&version_id))).await
    {
        return Ok(Some(reason));
    }

    for library in loader_libraries(manifest.libraries, maven_base)? {
        let rel_path = library_rel_path(&library)?;
        let path = base.join("libraries").join(&rel_path);
        let metadata = match tokio::fs::metadata(&path).await {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Some(format!("Отсутствует файл: {}", rel_path.display())))
            }
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("Не удалось прочитать файл {}", rel_path.display()))
            }
        };
        if library.size > 0 && metadata.len() != library.size as u64 {
            return Ok(Some(format!(
                "Размер файла не совпадает: {} (ожидалось {} байт, найдено {})",
                rel_path.display(),
                library.size,
                metadata.len()
            )));
        }
    }
    Ok(None)
}
