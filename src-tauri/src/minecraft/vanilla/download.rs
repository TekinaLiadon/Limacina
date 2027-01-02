use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

use anyhow::Result;
use std::fs as std_fs;
use std::io as std_io;

use crate::utils::download_file::write_atomic;
use crate::utils::errors::LauncherError;
use crate::{
    log_err, log_info,
    minecraft::vanilla::rules::is_rule_allowed,
    minecraft::vanilla::structs::{Artifact, AssetIndexContent, Library, VersionDetailsManifest},
    utils::{
        blocking,
        env_info::{ensure_safe_relative_path, get_arch_label, get_current_os},
        fs_ops::remove_dir_if_exists,
        integrity::IntegrityTarget,
        step_events::{StepChannel, StepHandle},
    },
};

fn ensure_valid_sha1(hash: &str) -> Result<()> {
    if hash.len() == 40 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(());
    }
    Err(
        LauncherError::ManifestParse(format!("Некорректный SHA1 хеш ассета в манифесте: {hash}"))
            .into(),
    )
}

pub struct VanillaPhaseInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub integrity_noun: &'static str,
}

pub const PHASE_CLIENT: VanillaPhaseInfo = VanillaPhaseInfo {
    id: "mc.jar",
    label: "Клиент игры",
    integrity_noun: "клиентский jar",
};
pub const PHASE_LIBRARIES: VanillaPhaseInfo = VanillaPhaseInfo {
    id: "mc.libs",
    label: "Библиотеки игры",
    integrity_noun: "библиотеки",
};
pub const PHASE_NATIVES: VanillaPhaseInfo = VanillaPhaseInfo {
    id: "mc.natives",
    label: "Нативные библиотеки",
    integrity_noun: "нативные библиотеки",
};
pub const PHASE_ASSET_INDEX: VanillaPhaseInfo = VanillaPhaseInfo {
    id: "mc.assets.index",
    label: "Загрузка индекса ресурсов",
    integrity_noun: "индекс ассетов",
};
pub const PHASE_ASSETS: VanillaPhaseInfo = VanillaPhaseInfo {
    id: "mc.assets",
    label: "Загрузка ресурсов",
    integrity_noun: "ассеты",
};

pub struct VanillaTargetSet {
    pub client: IntegrityTarget,
    pub libraries: Vec<IntegrityTarget>,
    pub asset_index: IntegrityTarget,
}

pub fn collect_install_targets(manifest: &VersionDetailsManifest) -> Result<VanillaTargetSet> {
    Ok(VanillaTargetSet {
        client: collect_client_jar_target(manifest)?,
        libraries: collect_library_targets(manifest)?,
        asset_index: collect_asset_index_target(manifest)?,
    })
}

fn native_artifact_for_os<'a>(lib: &'a Library, current_os: &str) -> Option<&'a Artifact> {
    let natives_map = lib.natives.as_ref()?;
    let classifier_template = natives_map.get(current_os)?;
    let arch = if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    };
    let classifier = classifier_template.replace("${arch}", arch);
    let classifiers = &lib.downloads.as_ref()?.classifiers.as_ref()?;
    classifiers.get(&classifier)
}

pub async fn read_asset_index(path: &Path) -> Result<AssetIndexContent> {
    let content = tokio::fs::read_to_string(path).await.map_err(|e| {
        LauncherError::ManifestParse(format!(
            "Не удалось прочитать индекс ресурсов: {path:?}: {e:#}"
        ))
    })?;
    serde_json::from_str(&content).map_err(|e| {
        LauncherError::ManifestParse(format!("Не удалось разобрать индекс ресурсов: {e:#}")).into()
    })
}

pub fn collect_natives_to_extract(
    manifest: &VersionDetailsManifest,
) -> Result<Vec<(PathBuf, Option<Vec<String>>)>> {
    let current_os = get_current_os();
    let mut natives_to_extract: Vec<(PathBuf, Option<Vec<String>>)> = Vec::new();
    let mut queued: HashSet<PathBuf> = HashSet::new();

    for lib in &manifest.libraries {
        if !is_current_platform_library(lib) {
            continue;
        }

        let exclude = lib.extract.as_ref().and_then(|e| e.exclude.clone());

        if is_native_jar(&lib.name) {
            if let Some(artifact) = lib
                .downloads
                .as_ref()
                .and_then(|downloads| downloads.artifact.as_ref())
            {
                if !artifact.url.is_empty() {
                    queue_native_jar(&mut natives_to_extract, &mut queued, artifact, exclude)?;
                }
            }
            continue;
        }

        if let Some(native_artifact) = native_artifact_for_os(lib, current_os) {
            queue_native_jar(
                &mut natives_to_extract,
                &mut queued,
                native_artifact,
                exclude,
            )?;
        }
    }

    Ok(natives_to_extract)
}

fn queue_native_jar(
    natives_to_extract: &mut Vec<(PathBuf, Option<Vec<String>>)>,
    queued: &mut HashSet<PathBuf>,
    artifact: &Artifact,
    exclude: Option<Vec<String>>,
) -> Result<()> {
    ensure_safe_relative_path(&artifact.path, "пути библиотеки в манифесте")?;
    let rel_path = PathBuf::from("libraries").join(&artifact.path);
    if queued.insert(rel_path.clone()) {
        natives_to_extract.push((rel_path, exclude));
    }
    Ok(())
}

pub const NATIVES_VERSION_MARKER: &str = ".mc-version";

pub async fn natives_match_version(natives_dir: &Path, mc_version: &str) -> bool {
    match tokio::fs::read_to_string(natives_dir.join(NATIVES_VERSION_MARKER)).await {
        Ok(stored) => stored.trim() == mc_version,
        Err(_) => false,
    }
}

async fn write_natives_version_marker(natives_dir: &Path, mc_version: &str) -> Result<()> {
    write_atomic(
        &natives_dir.join(NATIVES_VERSION_MARKER),
        mc_version.as_bytes(),
    )
    .await
}

pub async fn extract_natives(
    base_path: &Path,
    natives_rel_paths: Vec<(PathBuf, Option<Vec<String>>)>,
    mc_version: &str,
) -> Result<()> {
    let natives_dir = base_path.join("natives");
    let natives_to_extract = natives_rel_paths
        .into_iter()
        .map(|(rel, exclude)| (base_path.join(rel), exclude))
        .collect();

    clear_natives_dir(&natives_dir).await?;
    let outcome = async {
        extract_native(natives_to_extract, natives_dir.clone()).await?;
        write_natives_version_marker(&natives_dir, mc_version).await
    }
    .await;
    match outcome {
        Ok(()) => Ok(()),
        Err(e) => {
            if let Err(wipe_error) = clear_natives_dir(&natives_dir).await {
                log_err!(
                    "Не удалось очистить natives после сбоя распаковки: {:?}",
                    wipe_error
                );
            }
            Err(e)
        }
    }
}

pub async fn extract_natives_phase(
    channel: StepChannel,
    base_path: &Path,
    natives_rel_paths: Vec<(PathBuf, Option<Vec<String>>)>,
    mc_version: &str,
) -> Result<()> {
    let step = StepHandle::start_channel(channel, PHASE_NATIVES.id, PHASE_NATIVES.label);
    if matches!(channel, StepChannel::Integrity) {
        step.set_total(1);
    }
    if natives_match_version(&base_path.join("natives"), mc_version).await {
        step.finish(true);
        return Ok(());
    }
    step.detail("Распаковка");
    if let Err(error) = extract_natives(base_path, natives_rel_paths, mc_version).await {
        step.fail(match channel {
            StepChannel::Integrity => "Не удалось распаковать нативные библиотеки".to_string(),
            _ => error.to_string(),
        });
        return Err(error);
    }
    step.finish(false);
    Ok(())
}

async fn clear_natives_dir(natives_dir: &Path) -> Result<()> {
    remove_dir_if_exists(natives_dir).await.map_err(|e| {
        LauncherError::DiskIo(format!(
            "Не удалось очистить папку natives {natives_dir:?}: {e:#}"
        ))
    })?;
    Ok(())
}

fn should_download_library(lib_name: &str) -> bool {
    should_download_library_for(lib_name, get_current_os(), get_arch_label())
}

pub(super) fn is_current_platform_library(lib: &Library) -> bool {
    is_rule_allowed(lib.rules.as_deref()) && should_download_library(&lib.name)
}

fn should_download_library_for(lib_name: &str, os: &str, arch: &str) -> bool {
    match maven_classifier(lib_name) {
        Some(classifier) => {
            if native_classifiers_for(os, arch).contains(&classifier) {
                return true;
            }
            if is_platform_classifier(classifier) {
                return false;
            }
            !classifier.contains("natives-")
        }
        None => !lib_name.contains("natives-"),
    }
}

fn maven_classifier(lib_name: &str) -> Option<&str> {
    lib_name.split(':').nth(3)
}

fn native_classifiers_for(os: &str, arch: &str) -> &'static [&'static str] {
    match (os, arch) {
        ("windows", "x86") => &["natives-windows-x86"],
        ("windows", "aarch64") => &["natives-windows-arm64"],
        ("windows", _) => &["natives-windows"],
        ("osx", "x86_64") => &["natives-macos", "natives-osx", "osx-x86_64"],
        ("osx", "aarch64") => &["natives-macos-arm64", "osx-aarch_64"],
        ("osx", _) => &["natives-macos", "natives-osx"],
        ("linux", "x86_64") => &["natives-linux", "linux-x86_64"],
        ("linux", "aarch64") => &["natives-linux-arm64", "linux-aarch_64"],
        ("linux", _) => &["natives-linux"],
        _ => &[],
    }
}

const PLATFORM_CLASSIFIERS: &[&str] = &[
    "natives-windows",
    "natives-windows-x86",
    "natives-windows-arm64",
    "natives-macos",
    "natives-macos-arm64",
    "natives-osx",
    "natives-linux",
    "natives-linux-arm64",
    "natives-linux-arm32",
    "linux-x86_64",
    "linux-aarch_64",
    "osx-x86_64",
    "osx-aarch_64",
];

fn is_platform_classifier(classifier: &str) -> bool {
    PLATFORM_CLASSIFIERS.contains(&classifier)
}

fn is_native_jar(lib_name: &str) -> bool {
    lib_name.contains("natives-")
}

async fn extract_native(
    natives_to_extract: Vec<(PathBuf, Option<Vec<String>>)>,
    natives_dir: PathBuf,
) -> Result<()> {
    log_info!("\n=== Извлечение natives ===");
    log_info!(
        "Всего JAR файлов для извлечения: {}",
        natives_to_extract.len()
    );

    let mut written_by: HashMap<String, PathBuf> = HashMap::new();
    for (jar_path, exclude_rules) in &natives_to_extract {
        let file_names = extract_natives_from_jar(jar_path, &natives_dir, exclude_rules)
            .await
            .map_err(|e| {
                LauncherError::GameDownload(format!(
                    "Не удалось распаковать natives из {jar_path:?}: {e:#}"
                ))
            })?;
        for file_name in file_names {
            if let Some(first_jar) = written_by.insert(file_name.clone(), jar_path.clone()) {
                return Err(LauncherError::GameDownload(format!(
                    "Конфликт имён natives: файл {file_name} содержится и в {first_jar:?}, и в {jar_path:?}"
                ))
                .into());
            }
        }
    }
    log_info!("Всего извлечено нативных файлов: {}", written_by.len());

    Ok(())
}

async fn extract_natives_from_jar(
    jar_path: &Path,
    natives_dir: &Path,
    exclude_rules: &Option<Vec<String>>,
) -> Result<Vec<String>> {
    log_info!("  Извлекаем natives из: {:?}", jar_path);

    if !jar_path.exists() {
        return Err(
            LauncherError::GameDownload(format!("JAR файл не существует: {jar_path:?}")).into(),
        );
    }

    let jar_path_buf = jar_path.to_path_buf();
    let natives_dir_buf = natives_dir.to_path_buf();
    let exclude_rules_owned = exclude_rules.clone();

    let extracted_names = blocking(
        "Ошибка при выполнении синхронного потока (spawn_blocking)",
        move || -> Result<Vec<String>> {
            std_fs::create_dir_all(&natives_dir_buf).map_err(|e| {
                LauncherError::DiskIo(format!(
                    "Не удалось создать директорию: {natives_dir_buf:?}: {e:#}"
                ))
            })?;
            let std_file = std_fs::File::open(&jar_path_buf).map_err(|e| {
                LauncherError::DiskIo(format!("Не удалось открыть JAR: {jar_path_buf:?}: {e:#}"))
            })?;
            let mut archive = ZipArchive::new(std_file).map_err(|e| {
                LauncherError::DiskIo(format!(
                    "Не удалось прочитать ZIP архив: {jar_path_buf:?}: {e:#}"
                ))
            })?;

            let mut written_names: Vec<String> = Vec::new();
            for i in 0..archive.len() {
                let mut file = archive.by_index(i)?;
                let name = file
                    .name()
                    .map_err(|e| {
                        LauncherError::DiskIo(format!(
                            "Не удалось прочитать имя записи архива: {jar_path_buf:?}: {e:#}"
                        ))
                    })?
                    .to_string();

                if name.ends_with('/') {
                    continue;
                }

                if should_exclude(&name, &exclude_rules_owned) {
                    continue;
                }

                if name.starts_with("META-INF") {
                    continue;
                }

                let is_native = name.ends_with(".dll")
                    || name.ends_with(".so")
                    || name.ends_with(".dylib")
                    || name.ends_with(".jnilib");

                if !is_native {
                    continue;
                }

                let file_name = Path::new(&name)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| name.clone());
                let out_path = natives_dir_buf.join(&file_name);

                let mut out_file = std_fs::File::create(&out_path).map_err(|e| {
                    LauncherError::DiskIo(format!("Не удалось создать файл: {out_path:?}: {e:#}"))
                })?;
                std_io::copy(&mut file, &mut out_file).map_err(|e| {
                    LauncherError::DiskIo(format!("Не удалось записать файл: {out_path:?}: {e:#}"))
                })?;

                written_names.push(file_name.clone());
                log_info!("    {}", file_name);
            }

            Ok(written_names)
        },
    )
    .await
    .map_err(|e| LauncherError::GameProcess(format!("{e:#}")))??;

    Ok(extracted_names)
}

fn should_exclude(file_name: &str, exclude_rules: &Option<Vec<String>>) -> bool {
    if let Some(excludes) = exclude_rules {
        for exclude in excludes {
            if file_name.starts_with(exclude.trim_end_matches('/')) {
                return true;
            }
        }
    }
    false
}

pub fn collect_client_jar_target(manifest: &VersionDetailsManifest) -> Result<IntegrityTarget> {
    ensure_safe_relative_path(&manifest.id, "id версии в манифесте")?;
    Ok(IntegrityTarget::sha1_url(
        PathBuf::from(format!("{}.jar", manifest.id)),
        &manifest.downloads.client.sha1,
        manifest.downloads.client.url.clone(),
    ))
}

fn library_artifact_target(
    artifact: &Artifact,
    lib_name: &str,
    what: &str,
    queued: &mut HashSet<PathBuf>,
) -> Result<Option<IntegrityTarget>> {
    let rel_path = PathBuf::from(format!("libraries/{}", artifact.path));
    if artifact.url.is_empty() || queued.contains(&rel_path) {
        return Ok(None);
    }
    ensure_safe_relative_path(&artifact.path, "пути библиотеки в манифесте")?;
    if artifact.sha1.is_empty() {
        return Err(LauncherError::ManifestParse(format!("У библиотеки {lib_name} {what}")).into());
    }
    queued.insert(rel_path.clone());
    Ok(Some(IntegrityTarget::sha1_url(
        rel_path,
        &artifact.sha1,
        artifact.url.clone(),
    )))
}

pub fn collect_library_targets(manifest: &VersionDetailsManifest) -> Result<Vec<IntegrityTarget>> {
    let current_os = get_current_os();
    let mut targets = Vec::new();
    let mut queued: HashSet<PathBuf> = HashSet::new();

    for lib in &manifest.libraries {
        if !is_current_platform_library(lib) {
            continue;
        }

        for (artifact, what) in [
            (
                lib.downloads
                    .as_ref()
                    .and_then(|downloads| downloads.artifact.as_ref()),
                "в манифесте нет SHA1 хеша",
            ),
            (
                native_artifact_for_os(lib, current_os),
                "нет SHA1 хеша у natives-артефакта",
            ),
        ] {
            let Some(artifact) = artifact else {
                continue;
            };
            let target = library_artifact_target(artifact, &lib.name, what, &mut queued)?;
            targets.extend(target);
        }
    }

    Ok(targets)
}

pub fn collect_asset_index_target(manifest: &VersionDetailsManifest) -> Result<IntegrityTarget> {
    ensure_safe_relative_path(&manifest.asset_index.id, "id индекса ресурсов в манифесте")?;
    Ok(IntegrityTarget::sha1_url(
        PathBuf::from(format!("assets/indexes/{}.json", manifest.asset_index.id)),
        &manifest.asset_index.sha1,
        manifest.asset_index.url.clone(),
    ))
}

pub fn collect_asset_targets(asset_index: &AssetIndexContent) -> Result<Vec<IntegrityTarget>> {
    let mut targets = Vec::new();
    let mut queued: HashSet<PathBuf> = HashSet::new();
    for asset in asset_index.objects.values() {
        ensure_valid_sha1(&asset.hash)?;
        let hash_prefix = &asset.hash[..2];
        let rel_path = PathBuf::from(format!("assets/objects/{hash_prefix}/{}", asset.hash));
        if !queued.insert(rel_path.clone()) {
            continue;
        }
        targets.push(IntegrityTarget::sha1_url(
            rel_path,
            &asset.hash,
            format!(
                "https://resources.download.minecraft.net/{hash_prefix}/{}",
                asset.hash
            ),
        ));
    }
    Ok(targets)
}

async fn count_missing_asset_bytes(base_path: &Path, asset_index: &AssetIndexContent) -> u64 {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut needed: u64 = 0;
    for asset in asset_index.objects.values() {
        if !seen.insert(asset.hash.as_str()) {
            continue;
        }
        let Some(hash_prefix) = asset.hash.get(..2) else {
            continue;
        };
        let rel_path = PathBuf::from(format!("assets/objects/{hash_prefix}/{}", asset.hash));
        let present = tokio::fs::try_exists(base_path.join(&rel_path))
            .await
            .unwrap_or(false);
        if !present {
            needed += asset.size;
        }
    }
    needed
}

pub async fn preflight_asset_disk_space(
    base_path: &Path,
    asset_index: &AssetIndexContent,
) -> Result<()> {
    let needed = count_missing_asset_bytes(base_path, asset_index).await;
    if needed == 0 {
        return Ok(());
    }
    let probe_path = base_path.to_path_buf();
    let available = blocking(
        "Не удалось определить свободное место на диске",
        move || crate::utils::disk_space::available_bytes(&probe_path),
    )
    .await
    .ok()
    .flatten();
    let Some(available) = available else {
        log_info!(
            "[preflight] Не удалось определить диск для {:?}, проверка свободного места пропущена",
            base_path
        );
        return Ok(());
    };
    if available < needed {
        return Err(LauncherError::DiskIo(format!(
            "Недостаточно свободного места на диске: для ресурсов игры требуется ещё {}, доступно {}",
            crate::utils::disk_space::format_bytes(needed),
            crate::utils::disk_space::format_bytes(available)
        ))
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
