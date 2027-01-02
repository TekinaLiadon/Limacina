pub mod alternative_java;

use anyhow::{Context, Result};
use std::{
    cmp::Ordering,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering as AtomicOrdering},
};
use walkdir::WalkDir;

use crate::utils::errors::LauncherError;
use crate::{
    log_err, log_info,
    minecraft::manifest::get_manifest_version,
    minecraft::vanilla::manifest::load_vanilla_index,
    state::dto::ProjectConfig,
    step_try,
    utils::{
        blocking, compare_versions,
        download_file::download_file,
        env_info::{get_arch, get_current_os, launcher_path},
        fs_ops::{remove_dir_if_exists, remove_file_if_exists},
        release_version,
        step_events::StepHandle,
    },
};
use tokio::fs;

pub async fn install_java(config: &ProjectConfig) -> Result<(PathBuf, String)> {
    let java_version = resolve_java_version(&config.mc_version).await;
    let java_dir = launcher_path(None)?.join("java").join(&java_version);

    let check_step = StepHandle::start("java.check", "Проверка Java");
    let check_dir = java_dir.join("eclipse");
    let installed = blocking(
        "Не удалось проверить установленную Java",
        move || find_java_executable(&check_dir),
    )
    .await
    .and_then(|inner| inner)
    .ok();
    if let Some(executable_path) = installed {
        log_info!(
            "[java] Java {} уже установлена: {:?}",
            java_version,
            executable_path
        );
        check_step.finish(true);
        return Ok((executable_path, java_version));
    }
    check_step.finish(false);

    let download_step = StepHandle::start("java.download", "Скачивание Java");
    let archive_path = step_try!(
        download_step,
        download_archive(&java_dir, &java_version).await
    );
    download_step.finish(false);

    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }

    let extract_step = StepHandle::start("java.extract", "Распаковка Java");
    let executable_path = step_try!(
        extract_step,
        install_java_archive(&java_dir, &archive_path, "eclipse", None).await
    );
    extract_step.finish(false);

    Ok((executable_path, java_version))
}

pub(crate) fn parse_java_major(version: &str) -> Result<u32> {
    let major = version.split('.').next().unwrap_or(version);
    major.trim().parse::<u32>().map_err(|e| {
        LauncherError::Java(format!(
            "Не удалось определить мажорную версию Java: {version}: {e:#}"
        ))
        .into()
    })
}

fn adoptium_os(os: &str) -> &str {
    match os {
        "osx" => "mac",
        other => other,
    }
}

async fn download_archive(java_dir: &Path, java_version: &str) -> Result<PathBuf> {
    let os = adoptium_os(get_current_os());
    let arch = match get_arch()? {
        "x86_64" => "x64",
        other => other,
    };
    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/{}/{}/jre/hotspot/normal/eclipse",
        java_version, os, arch
    );

    let extension = if cfg!(target_os = "windows") {
        "zip"
    } else {
        "tar.gz"
    };
    let archive_path = java_dir.join(format!("archive.{}", extension));

    remove_stale_archive(&archive_path).await?;
    download_file(&url, &archive_path).await?;
    Ok(archive_path)
}

pub(crate) async fn remove_stale_archive(archive_path: &Path) -> Result<()> {
    remove_file_if_exists(archive_path)
        .await
        .with_context(|| format!("Не удалось удалить прежний архив Java {archive_path:?}"))
}

pub(crate) fn get_java_version(mc_version: &str) -> String {
    let base_version = release_version(mc_version);

    if compare_versions(base_version, "26.1") != Ordering::Less {
        "25".to_string()
    } else if compare_versions(base_version, "1.20.5") != Ordering::Less {
        "21".to_string()
    } else if compare_versions(base_version, "1.16.5") == Ordering::Greater {
        "17".to_string()
    } else {
        "8".to_string()
    }
}

async fn manifest_java_major(mc_version: &str) -> Option<u32> {
    let versions = load_vanilla_index().await.ok()?;
    let manifest = get_manifest_version(mc_version, versions).await.ok()?;
    manifest.java_version.map(|j| j.major_version)
}

pub(crate) async fn resolve_java_version(mc_version: &str) -> String {
    match manifest_java_major(mc_version).await {
        Some(major) => {
            log_info!(
                "[java] Для Minecraft {} по манифесту требуется Java {}",
                mc_version,
                major
            );
            major.to_string()
        }
        None => {
            let fallback = get_java_version(mc_version);
            log_info!(
                "[java] Требуемая версия Java недоступна из манифеста, для Minecraft {} выбрана Java {}",
                mc_version,
                fallback
            );
            fallback
        }
    }
}

fn is_extract_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(AtomicOrdering::Relaxed))
}

pub(crate) async fn install_java_archive(
    java_parent: &Path,
    archive_path: &Path,
    vendor: &str,
    cancel: Option<&AtomicBool>,
) -> Result<PathBuf> {
    let result = install_java_archive_inner(java_parent, archive_path, vendor, cancel).await;
    if result.is_err() {
        remove_archive_best_effort(archive_path).await;
    }
    result
}

async fn install_java_archive_inner(
    java_parent: &Path,
    archive_path: &Path,
    vendor: &str,
    cancel: Option<&AtomicBool>,
) -> Result<PathBuf> {
    let staging_dir = java_parent.join(format!("staging_{vendor}"));
    cleanup_staging_dir(&staging_dir).await?;
    fs::create_dir_all(&staging_dir).await.with_context(|| {
        format!("Не удалось создать временную папку распаковки Java {staging_dir:?}")
    })?;

    if is_extract_cancelled(cancel) {
        cleanup_staging_dir(&staging_dir).await?;
        return Err(LauncherError::Cancelled.into());
    }

    let staging_extract = staging_dir.clone();
    let archive_extract = archive_path.to_path_buf();
    blocking(
        "Не удалось распаковать архив Java",
        move || extract_archive(&archive_extract, &staging_extract),
    )
    .await??;

    if is_extract_cancelled(cancel) {
        cleanup_staging_dir(&staging_dir).await?;
        return Err(LauncherError::Cancelled.into());
    }

    let staging_for_root = staging_dir.clone();
    let source_root = blocking(
        "Не удалось определить корневой каталог Java",
        move || staging_root(&staging_for_root),
    )
    .await??;

    let vendor_path = java_parent.join(vendor);
    remove_dir_if_exists(&vendor_path)
        .await
        .with_context(|| format!("Не удалось удалить предыдущую установку Java {vendor_path:?}"))?;

    fs::rename(&source_root, &vendor_path)
        .await
        .with_context(|| {
            format!("Не удалось переместить Java из {source_root:?} в {vendor_path:?}")
        })?;

    if staging_dir.exists() {
        remove_dir_best_effort(&staging_dir).await;
    }
    remove_archive_best_effort(archive_path).await;

    let find_dir = vendor_path.clone();
    let executable_path = blocking(
        "Не удалось найти исполняемый файл Java",
        move || find_java_executable(&find_dir),
    )
    .await??;
    Ok(executable_path)
}

async fn cleanup_staging_dir(staging_dir: &Path) -> Result<()> {
    remove_dir_if_exists(staging_dir).await.with_context(|| {
        format!("Не удалось удалить временную папку распаковки Java {staging_dir:?}")
    })
}

fn staging_root(staging_dir: &Path) -> Result<PathBuf> {
    let entries = std::fs::read_dir(staging_dir).with_context(|| {
        format!("Не удалось прочитать временную папку распаковки Java {staging_dir:?}")
    })?;
    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| {
            format!("Не удалось прочитать временную папку распаковки Java {staging_dir:?}")
        })?;
        let path = entry.path();
        if path.is_dir() {
            candidates.push(path);
        }
    }
    candidates.sort();
    candidates.push(staging_dir.to_path_buf());

    candidates
        .iter()
        .find(|path| find_java_executable(path).is_ok())
        .cloned()
        .ok_or_else(|| {
            LauncherError::Java(format!(
                "В распакованном архиве Java не найден исполняемый файл bin/java в {staging_dir:?}"
            ))
            .into()
        })
}

async fn remove_archive_best_effort(archive_path: &Path) {
    if let Err(e) = fs::remove_file(archive_path).await {
        log_err!(
            "[java] Не удалось удалить архив Java {:?}: {e:#}",
            archive_path
        );
    }
}

async fn remove_dir_best_effort(dir: &Path) {
    if let Err(e) = fs::remove_dir_all(dir).await {
        log_err!("[java] Не удалось удалить временную папку {:?}: {e:#}", dir);
    }
}

pub fn cleanup_stale_java_staging(root: &Path) -> u64 {
    let mut removed = 0u64;
    let Ok(version_dirs) = std::fs::read_dir(root.join("java")) else {
        return removed;
    };
    for version_dir in version_dirs.filter_map(|entry| entry.ok()) {
        if !version_dir.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(version_dir.path()) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok()) {
            let is_staging = entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("staging_"))
                && entry.file_type().is_ok_and(|t| t.is_dir());
            if is_staging && std::fs::remove_dir_all(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

pub(crate) fn extract_archive(archive_path: &Path, target_dir: &Path) -> Result<()> {
    extract_archive_with_limit(
        archive_path,
        target_dir,
        crate::utils::zip::MAX_EXTRACT_TOTAL_BYTES,
    )
}

pub(crate) fn extract_archive_with_limit(
    archive_path: &Path,
    target_dir: &Path,
    max_total_bytes: u64,
) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        crate::utils::zip::extract_zip_with_limit(archive_path, target_dir, max_total_bytes)?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        use flate2::read::GzDecoder;
        use std::fs::File;
        use tar::Archive;

        let file = File::open(archive_path).map_err(|e| {
            LauncherError::Java(format!("Не удалось открыть архив {archive_path:?}: {e:#}"))
        })?;
        let tar = GzDecoder::new(file);
        let mut archive = Archive::new(tar);

        let mut total_bytes: u64 = 0;
        let entries = archive.entries().map_err(|e| {
            LauncherError::Java(format!(
                "Не удалось прочитать записи архива {archive_path:?}: {e:#}"
            ))
        })?;
        for entry in entries {
            let mut entry = entry.map_err(|e| {
                LauncherError::Java(format!(
                    "Не удалось прочитать запись архива {archive_path:?}: {e:#}"
                ))
            })?;
            let entry_size = entry.header().size().map_err(|e| {
                LauncherError::Java(format!(
                    "Не удалось прочитать размер записи архива {archive_path:?}: {e:#}"
                ))
            })?;
            total_bytes += entry_size;
            if total_bytes > max_total_bytes {
                return Err(LauncherError::Java(format!(
                    "Суммарный размер записей архива превышает лимит {max_total_bytes} байт"
                ))
                .into());
            }
            entry.unpack_in(target_dir).map_err(|e| {
                LauncherError::Java(format!(
                    "Не удалось распаковать запись архива {archive_path:?} в {target_dir:?}: {e:#}"
                ))
            })?;
        }
    }

    Ok(())
}

pub(crate) fn find_java_executable(base_dir: &Path) -> Result<PathBuf> {
    let target_name = if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    };

    for entry in WalkDir::new(base_dir)
        .sort_by_file_name()
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() && entry.file_name() == target_name {
            if let Some(parent) = entry.path().parent() {
                if parent.file_name().and_then(|n| n.to_str()) == Some("bin") {
                    return Ok(entry.into_path());
                }
            }
        }
    }
    Err(LauncherError::Java(format!(
        "Не удалось найти исполняемый файл Java (bin/java) в {base_dir:?}"
    ))
    .into())
}

#[cfg(test)]
mod tests;
