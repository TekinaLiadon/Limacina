use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use anyhow::{bail, Result};

use crate::log_err;
use crate::log_info;
use crate::modrinth::structs::{ManifestEntry, ModrinthVersion};
use crate::utils::download_file::{download_and_verify_with, download_file_limited, sha1_matches};
use crate::utils::env_info::is_safe_relative_path;
use crate::utils::errors::LauncherError;
use crate::utils::semaphore::{semaphore_core, SemaphoreInfo};

use super::cleanup::remove_mod_file_if_untracked;
use super::manifest::{load_manifest, save_manifest, MANIFEST_WRITE_LOCK};
use super::resolve::{fetch_project_display_info, primary_file, resolve_project};

static INSTALL_SEQ: AtomicU64 = AtomicU64::new(0);

const MAX_MOD_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

pub(super) fn mod_download_limit(declared: u64) -> u64 {
    if declared == 0 {
        MAX_MOD_DOWNLOAD_BYTES
    } else {
        declared.min(MAX_MOD_DOWNLOAD_BYTES)
    }
}

pub(super) fn ensure_safe_mod_url(url: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(url).map_err(|e| {
        LauncherError::Modrinth(format!("Некорректный URL файла мода {url:?}: {e}"))
    })?;
    if !parsed.username().is_empty() {
        bail!("URL файла мода не должен содержать учётные данные: {url}");
    }
    let https = parsed.scheme() == "https";
    let loopback = parsed
        .host_str()
        .is_some_and(|host| matches!(host, "127.0.0.1" | "::1" | "localhost"));
    if !(https || cfg!(test) && loopback) {
        bail!("URL файла мода должен использовать https: {url}");
    }
    Ok(())
}

pub struct InstallContext {
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub mods_dir: PathBuf,
    pub manifest_path: PathBuf,
}

#[derive(Debug)]
pub struct InstallReport {
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
    pub resolved: Vec<String>,
}

#[derive(Debug, Default)]
pub struct ModCleanupReport {
    pub removed: Vec<String>,
    pub failed: Vec<(String, String)>,
}

pub async fn install_project(
    ctx: &InstallContext,
    project_id: &str,
    version_id: Option<&str>,
) -> Result<InstallReport> {
    let mut visited: HashSet<String> = HashSet::new();
    let mut resolved: Vec<ModrinthVersion> = Vec::new();

    log_info!(
        "[modrinth] Установка мода {}: version_id={:?}, loaders={:?}, game_versions={:?}",
        project_id,
        version_id,
        ctx.loaders,
        ctx.game_versions
    );
    let installed_manifest = load_manifest(&ctx.manifest_path).await?;
    resolve_project(
        ctx,
        project_id,
        version_id,
        &mut visited,
        &mut resolved,
        &installed_manifest,
    )
    .await?;

    tokio::fs::create_dir_all(&ctx.mods_dir)
        .await
        .map_err(|e| {
            LauncherError::Modrinth(format!(
                "Не удалось создать директорию модов {:?}: {e:#}",
                ctx.mods_dir
            ))
        })?;

    let mut report = InstallReport {
        installed: Vec::new(),
        skipped: Vec::new(),
        resolved: resolved
            .iter()
            .map(|version| version.project_id.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect(),
    };
    report.resolved.sort();
    let mut installed_entries: Vec<ManifestEntry> = Vec::new();
    let mut pending: Vec<PendingModFile> = Vec::new();

    let project_ids: Vec<String> = resolved
        .iter()
        .map(|version| version.project_id.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let display_info = fetch_project_display_info(&project_ids).await;

    for version in &resolved {
        let file = primary_file(version)?;
        let sha1 = file.hashes.get("sha1").cloned().ok_or_else(|| {
            LauncherError::Modrinth(format!(
                "Файл версии {} без SHA1-хеша",
                version.version_number
            ))
        })?;

        if !is_safe_relative_path(&file.filename) {
            return Err(LauncherError::InvalidModFilename(file.filename.clone()).into());
        }

        let (title, icon_url, slug) = display_info
            .get(&version.project_id)
            .cloned()
            .unwrap_or_else(|| (version.name.clone(), None, None));

        let entry = ManifestEntry {
            project_id: version.project_id.clone(),
            slug,
            title,
            icon_url,
            filename: file.filename.clone(),
            sha1,
            version_id: version.id.clone(),
            version_number: version.version_number.clone(),
        };
        let dest = ctx.mods_dir.join(&entry.filename);

        if sha1_matches(&dest, &entry.sha1).await {
            log_info!(
                "[modrinth] Уже установлен: {} ({})",
                entry.filename,
                entry.version_number
            );
            report.skipped.push(entry.filename.clone());
        } else {
            ensure_safe_mod_url(&file.url)?;
            pending.push(PendingModFile {
                entry: entry.clone(),
                url: file.url.clone(),
                max_bytes: mod_download_limit(file.size),
            });
        }
        installed_entries.push(entry);
    }

    let install_seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let staged = download_mod_files(ctx, &pending, install_seq).await?;

    if let Err(error) = commit_install(ctx, &installed_entries, &staged).await {
        remove_staged_files(&staged).await;
        return Err(error);
    }

    for file in &staged {
        log_info!(
            "[modrinth] Установлен: {} ({})",
            file.entry.filename,
            file.entry.version_number
        );
        report.installed.push(file.entry.filename.clone());
    }
    Ok(report)
}

pub(super) struct StagedModFile {
    entry: ManifestEntry,
    staged: PathBuf,
}

struct AppliedModFile {
    dest: PathBuf,
    backup: Option<PathBuf>,
}

pub(super) async fn commit_install(
    ctx: &InstallContext,
    entries: &[ManifestEntry],
    staged: &[StagedModFile],
) -> Result<()> {
    let _write_guard = MANIFEST_WRITE_LOCK.lock().await;
    let mut manifest = load_manifest(&ctx.manifest_path).await?;

    let mut displaced: Vec<String> = Vec::new();
    for entry in entries {
        if let Some(previous) = manifest.mods.get(&entry.project_id) {
            if previous.filename != entry.filename {
                displaced.push(previous.filename.clone());
            }
        }
    }
    displaced.sort();
    displaced.dedup();

    for entry in entries {
        manifest
            .mods
            .insert(entry.project_id.clone(), entry.clone());
    }

    let applied = apply_staged_files(ctx, staged).await?;

    if let Err(error) = save_manifest(&ctx.manifest_path, &manifest).await {
        log_info!(
            "[modrinth] Сбой сохранения манифеста: перенесённые файлы возвращаются к состоянию до установки"
        );
        rollback_applied_files(&applied).await;
        return Err(error);
    }

    for filename in &displaced {
        remove_mod_file_if_untracked(&ctx.mods_dir, &manifest, filename).await;
    }
    remove_backups(&applied).await;
    Ok(())
}

async fn apply_staged_files(
    ctx: &InstallContext,
    staged: &[StagedModFile],
) -> Result<Vec<AppliedModFile>> {
    let mut applied: Vec<AppliedModFile> = Vec::with_capacity(staged.len());
    for file in staged {
        let dest = ctx.mods_dir.join(&file.entry.filename);
        let backup = match backup_existing_file(&dest, &file.staged).await {
            Ok(backup) => backup,
            Err(error) => {
                rollback_applied_files(&applied).await;
                return Err(error);
            }
        };
        if let Err(e) = tokio::fs::rename(&file.staged, &dest).await {
            log_info!(
                "[modrinth] Ошибка переноса файла {:?}: установка откатывается к состоянию до установки",
                file.entry.filename
            );
            if let Some(backup) = &backup {
                restore_backup(backup, &dest).await;
            }
            rollback_applied_files(&applied).await;
            return Err(LauncherError::Modrinth(format!(
                "Не удалось переместить скачанный мод {:?} в {dest:?}: {e:#}",
                file.staged
            ))
            .into());
        }
        applied.push(AppliedModFile { dest, backup });
    }
    Ok(applied)
}

async fn backup_existing_file(dest: &Path, staged: &Path) -> Result<Option<PathBuf>> {
    let metadata = match tokio::fs::symlink_metadata(dest).await {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(LauncherError::Modrinth(format!(
                "Не удалось проверить существующий файл мода {dest:?}: {e:#}"
            ))
            .into())
        }
    };
    if metadata.is_dir() {
        return Ok(None);
    }
    let backup = staged.with_extension("backup.part");
    tokio::fs::rename(dest, &backup).await.map_err(|e| {
        LauncherError::Modrinth(format!(
            "Не удалось сохранить прежний файл мода {dest:?}: {e:#}"
        ))
    })?;
    Ok(Some(backup))
}

async fn rollback_applied_files(applied: &[AppliedModFile]) {
    for file in applied.iter().rev() {
        if let Err(e) = tokio::fs::remove_file(&file.dest).await {
            if e.kind() != std::io::ErrorKind::NotFound {
                log_err!(
                    "[modrinth] Не удалось убрать новый файл мода {:?} при откате: {e}",
                    file.dest
                );
            }
        }
        if let Some(backup) = &file.backup {
            restore_backup(backup, &file.dest).await;
        }
    }
}

async fn restore_backup(backup: &Path, dest: &Path) {
    if let Err(e) = tokio::fs::rename(backup, dest).await {
        log_err!(
            "[modrinth] Не удалось вернуть прежний файл мода {dest:?} из {:?}: {e}",
            backup
        );
    }
}

async fn remove_backups(applied: &[AppliedModFile]) {
    for file in applied {
        let Some(backup) = &file.backup else {
            continue;
        };
        match tokio::fs::remove_file(backup).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log_err!(
                "[modrinth] Не удалось удалить резервную копию файла мода {:?}: {e}",
                backup
            ),
        }
    }
}

pub(super) struct PendingModFile {
    entry: ManifestEntry,
    url: String,
    max_bytes: u64,
}

pub(super) async fn download_mod_files(
    ctx: &InstallContext,
    pending: &[PendingModFile],
    install_seq: u64,
) -> Result<Vec<StagedModFile>> {
    if pending.is_empty() {
        return Ok(Vec::new());
    }

    let staged: Vec<StagedModFile> = pending
        .iter()
        .enumerate()
        .map(|(index, file)| StagedModFile {
            entry: file.entry.clone(),
            staged: ctx.mods_dir.join(staged_mod_filename(
                &file.entry.filename,
                install_seq,
                index,
            )),
        })
        .collect();

    let mut file_data: HashMap<PathBuf, (String, u64)> = HashMap::new();
    let mut list: Vec<SemaphoreInfo> = Vec::new();
    for (file, staged_file) in pending.iter().zip(&staged) {
        file_data.insert(
            staged_file.staged.clone(),
            (file.entry.sha1.clone(), file.max_bytes),
        );
        list.push(SemaphoreInfo {
            url: file.url.clone(),
            dest: staged_file
                .staged
                .file_name()
                .map(PathBuf::from)
                .ok_or_else(|| {
                    LauncherError::Modrinth(format!(
                        "Некорректное staging-имя для файла мода {}",
                        file.entry.filename
                    ))
                })?,
        });
    }
    let file_data = Arc::new(file_data);

    let futures = semaphore_core(
        ctx.mods_dir.clone(),
        list,
        move |url, dest| {
            let file_data = Arc::clone(&file_data);
            async move {
                let (expected, max_bytes) = file_data.get(&dest).cloned().ok_or_else(|| {
                    LauncherError::Modrinth(format!("Нет данных проверки для файла мода {dest:?}"))
                })?;
                download_and_verify_with(
                    &dest,
                    Some(expected.as_str()),
                    false,
                    move |path| async move {
                        download_file_limited(&url, &path, Some(max_bytes)).await
                    },
                )
                .await
                .map(|_| ())
            }
        },
        None::<fn(&str)>,
    );
    let results = futures::future::join_all(futures).await;

    let mut first_error: Option<anyhow::Error> = None;
    for (file, result) in pending.iter().zip(results) {
        if let Err(e) = result {
            log_err!(
                "[modrinth] Файл мода {} не скачан: {:?}",
                file.entry.filename,
                e
            );
            if first_error.is_none() {
                first_error = Some(e);
            }
        }
    }

    if let Some(error) = first_error {
        remove_staged_files(&staged).await;
        return Err(error);
    }
    Ok(staged)
}

pub(super) fn staged_mod_filename(filename: &str, install_seq: u64, index: usize) -> String {
    format!(
        "{filename}.{}.{}.{}.part",
        std::process::id(),
        install_seq,
        index
    )
}

pub(super) async fn remove_staged_files(staged: &[StagedModFile]) {
    for file in staged {
        match tokio::fs::remove_file(&file.staged).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log_err!(
                "[modrinth] Не удалось удалить временный файл мода {:?}: {e}",
                file.staged
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::modrinth::install::uninstall_project;

    #[tokio::test]
    async fn install_project_downloads_required_dependencies() {
        let mut env = ModrinthEnv::acquire("modrinth_install_deps").await;

        let jar_a = b"mod a jar".to_vec();
        let jar_b = b"mod b jar".to_vec();

        let mocks = mock_dependency_chain(&mut env, &jar_a, &jar_b).await;

        let ctx = env.install_ctx();

        let report = install_project(&ctx, "A", None)
            .await
            .expect("установка мода");

        assert_eq!(report.installed.len(), 2);
        assert_eq!(std::fs::read(ctx.mods_dir.join("A.jar")).unwrap(), jar_a);
        assert_eq!(std::fs::read(ctx.mods_dir.join("B.jar")).unwrap(), jar_b);

        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert_eq!(manifest.mods.len(), 2);
        assert_eq!(manifest.mods.get("A").unwrap().title, "Mod A");
        assert_eq!(manifest.mods.get("B").unwrap().version_number, "0.2.0");

        mocks.versions_a.assert_async().await;
        mocks.projects.assert_async().await;
        mocks.versions_b.assert_async().await;
        mocks.jar_a.assert_async().await;
        mocks.jar_b.assert_async().await;
    }

    #[tokio::test]
    async fn install_rejects_non_https_mod_url() {
        let mut env = ModrinthEnv::acquire("modrinth_mod_url_https").await;

        let version_a = version_json(
            "verA",
            "A",
            "1.0.0",
            "http://cdn.example.com/evil/a.jar".to_string(),
            sha1_hex(b"mod a jar"),
            b"mod a jar".len() as u64,
            json!([]),
        );
        mock_version_list(&mut env, version_a).await;

        let ctx = env.install_ctx();
        let error = install_project(&ctx, "A", None)
            .await
            .expect_err("URL файла мода без https должен отклоняться");

        assert!(
            error.to_string().contains("https"),
            "ошибка должна называть требование https: {error:#}"
        );
        assert!(
            mods_dir_file_names(&ctx).is_empty(),
            "скачивание по незащищённому URL не должно начинаться"
        );
    }

    #[test]
    fn mod_download_limit_treats_zero_declared_size_as_hard_cap() {
        assert_eq!(
            mod_download_limit(0),
            MAX_MOD_DOWNLOAD_BYTES,
            "недоверенный size == 0 не должен отключать границу размера"
        );
        assert_eq!(
            mod_download_limit(MAX_MOD_DOWNLOAD_BYTES + 1),
            MAX_MOD_DOWNLOAD_BYTES,
            "завышенный declared size не должен поднимать потолок"
        );
        assert_eq!(mod_download_limit(123), 123);
    }

    #[test]
    fn mod_url_checks_allow_https_and_test_loopback_only() {
        assert!(ensure_safe_mod_url("https://cdn.modrinth.com/data/A/versions/1/a.jar").is_ok());
        assert!(
            ensure_safe_mod_url("http://127.0.0.1:8080/a.jar").is_ok(),
            "loopback http разрешён только в тестовой сборке для mockito"
        );
        assert!(
            ensure_safe_mod_url("http://cdn.example.com/a.jar").is_err(),
            "внешний http должен отклоняться"
        );
        assert!(ensure_safe_mod_url("ftp://cdn.example.com/a.jar").is_err());
        assert!(
            ensure_safe_mod_url("https://user:pass@cdn.example.com/a.jar").is_err(),
            "учётные данные в URL файла мода должны отклоняться"
        );
        assert!(ensure_safe_mod_url("not a url").is_err());
    }

    #[tokio::test]
    async fn install_rejects_corrupted_download() {
        let mut env = ModrinthEnv::acquire("modrinth_install_corrupt").await;

        let version_a = version_json(
            "verA",
            "A",
            "1.0.0",
            format!("{}/cdn/a.jar", env.server.url()),
            sha1_hex(b"expected content"),
            b"expected content".len() as u64,
            json!([]),
        );
        mock_install_env(&mut env, version_a, b"corrupted content", 1).await;

        let ctx = env.install_ctx();

        let result = install_project(&ctx, "A", None).await;
        assert!(result.is_err());
        assert!(!ctx.mods_dir.join("A.jar").exists());
        assert!(load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста")
            .mods
            .is_empty());
    }

    #[tokio::test]
    async fn install_rejects_unsafe_filename() {
        let mut env = ModrinthEnv::acquire("modrinth_install_unsafe_filename").await;

        let mut version_a = version_json(
            "verA",
            "A",
            "1.0.0",
            format!("{}/cdn/a.jar", env.server.url()),
            sha1_hex(b"mod a jar"),
            b"mod a jar".len() as u64,
            json!([]),
        );
        version_a["files"][0]["filename"] = json!("../evil.jar");

        env.server
            .mock("GET", "/v2/project/A/version")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(json!([version_a]).to_string())
            .create_async()
            .await;

        let ctx = env.install_ctx();

        let result = install_project(&ctx, "A", None).await;
        assert!(result.is_err(), "мод с traversal-именем должен отклоняться");

        assert!(!ctx.mods_dir.join("evil.jar").exists());
        assert!(!env.project_dir().join("evil.jar").exists());
        assert!(load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста")
            .mods
            .is_empty());
    }

    #[tokio::test]
    async fn install_skips_existing_identical_file() {
        let mut env = ModrinthEnv::acquire("modrinth_install_skip").await;

        let jar_a = b"already installed".to_vec();
        let version_a = a_version(&env, &jar_a, json!([]));
        mock_install_env(&mut env, version_a, &jar_a, 0).await;

        let ctx = env.install_ctx();
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
        tokio::fs::write(ctx.mods_dir.join("A.jar"), &jar_a)
            .await
            .unwrap();

        let report = install_project(&ctx, "A", None)
            .await
            .expect("установка мода");

        assert!(report.installed.is_empty());
        assert_eq!(report.skipped, vec!["A.jar".to_string()]);
        assert!(load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста")
            .mods
            .contains_key("A"));
    }

    #[tokio::test]
    async fn install_update_replaces_previous_jar_file() {
        let mut env = ModrinthEnv::acquire("modrinth_install_update_replace").await;
        let (ctx, _jar_v1, jar_v2) =
            setup_installed_version_update(&mut env, Some("A-2.0.0.jar")).await;
        assert_eq!(mods_dir_file_names(&ctx), vec!["A.jar".to_string()]);

        install_project(&ctx, "A", None)
            .await
            .expect("обновление мода до v2");

        assert_eq!(
            mods_dir_file_names(&ctx),
            vec!["A-2.0.0.jar".to_string()],
            "в mods/ должен остаться только jar новой версии"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A-2.0.0.jar")).expect("jar v2"),
            jar_v2
        );

        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        let entry = manifest.mods.get("A").expect("запись проекта A");
        assert_eq!(entry.filename, "A-2.0.0.jar");
        assert_eq!(entry.version_number, "2.0.0");
        assert_eq!(manifest.mods.len(), 1);
    }

    #[tokio::test]
    async fn install_update_same_filename_overwrites_content() {
        let mut env = ModrinthEnv::acquire("modrinth_install_update_same_name").await;
        let (ctx, jar_v1, jar_v2) = setup_installed_version_update(&mut env, None).await;
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("jar v1"),
            jar_v1
        );

        install_project(&ctx, "A", None)
            .await
            .expect("обновление мода до v2");

        assert_eq!(
            mods_dir_file_names(&ctx),
            vec!["A.jar".to_string()],
            "обновление с тем же именем файла не должно дублировать jar"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("jar v2"),
            jar_v2
        );

        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert_eq!(
            manifest.mods.get("A").expect("запись A").version_number,
            "2.0.0"
        );
    }

    #[tokio::test]
    async fn install_pinned_version_installs_exactly_it() {
        let mut env = ModrinthEnv::acquire("modrinth_install_pinned").await;

        let jar_v1 = b"mod a v1".to_vec();
        let version_v1 = named_jar_version(&env, "ver1", "1.0.0", &jar_v1);

        mock_pinned_version(&mut env, version_v1, &jar_v1).await;

        let ctx = env.install_ctx();
        let report = install_project(&ctx, "A", Some("ver1"))
            .await
            .expect("установка версии по пину");

        assert_eq!(report.installed, vec!["A-1.0.0.jar".to_string()]);
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A-1.0.0.jar")).expect("jar v1"),
            jar_v1,
            "должен скачаться jar запиненной версии, а не последней release"
        );
        let entry = manifest_entry_of(&ctx, "A").await;
        assert_eq!(entry.version_id, "ver1");
        assert_eq!(entry.version_number, "1.0.0");
    }

    #[tokio::test]
    async fn install_pinned_downgrade_replaces_newer_jar() {
        let mut env = ModrinthEnv::acquire("modrinth_install_downgrade").await;

        let jar_v1 = b"mod a v1".to_vec();
        let jar_v2 = b"mod a v2".to_vec();
        let version_v1 = named_jar_version(&env, "ver1", "1.0.0", &jar_v1);
        let version_v2 = named_jar_version(&env, "ver2", "2.0.0", &jar_v2);

        mock_version_env(&mut env, version_v2, &jar_v2).await;
        let ctx = env.install_ctx();

        install_project(&ctx, "A", None)
            .await
            .expect("установка последней версии без пина");
        assert_eq!(
            mods_dir_file_names(&ctx),
            vec!["A-2.0.0.jar".to_string()],
            "без пина должна выбираться последняя версия из списка"
        );

        clear_response_cache_for_tests();
        mock_pinned_version(&mut env, version_v1, &jar_v1).await;

        install_project(&ctx, "A", Some("ver1"))
            .await
            .expect("даунгрейд до v1");

        assert_eq!(
            mods_dir_file_names(&ctx),
            vec!["A-1.0.0.jar".to_string()],
            "jar более новой версии не должен оставаться в mods"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A-1.0.0.jar")).expect("jar v1"),
            jar_v1
        );
        let entry = manifest_entry_of(&ctx, "A").await;
        assert_eq!(entry.version_id, "ver1");
        assert_eq!(entry.version_number, "1.0.0");
    }

    #[tokio::test]
    async fn concurrent_install_and_uninstall_keep_both_changes() {
        let mut env = ModrinthEnv::acquire("modrinth_race_manifest").await;

        let jar_a = b"mod a jar".to_vec();
        let version_a = a_version(&env, &jar_a, json!([]));
        mock_version_env(&mut env, version_a, &jar_a).await;

        let ctx = env.install_ctx();
        seed_mod_manifest(
            &ctx,
            vec![("B", manifest_entry("B", "hash-b", "verB1", "2.0.0"))],
        )
        .await;
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
        tokio::fs::write(ctx.mods_dir.join("B.jar"), b"b")
            .await
            .unwrap();

        let (install_result, uninstall_result) = tokio::join!(
            install_project(&ctx, "A", None),
            uninstall_project(&ctx, "B"),
        );
        install_result.expect("параллельная установка");
        uninstall_result.expect("параллельное удаление");

        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert!(
            manifest.mods.contains_key("A"),
            "параллельный uninstall не должен терять запись установки: {:?}",
            manifest.mods.keys().collect::<Vec<_>>()
        );
        assert!(
            !manifest.mods.contains_key("B"),
            "параллельная установка не должна откатывать удаление"
        );
        assert!(ctx.mods_dir.join("A.jar").exists());
        assert!(!ctx.mods_dir.join("B.jar").exists());
    }

    #[tokio::test]
    async fn concurrent_installs_same_filename_both_succeed() {
        let mut env = ModrinthEnv::acquire("modrinth_install_parallel_same_file").await;

        let jar_a = b"mod a jar".to_vec();
        let version_a = a_version(&env, &jar_a, json!([]));
        mock_version_list(&mut env, version_a).await;
        mock_cdn_jar(&mut env, "/cdn/a.jar", &jar_a).await;

        let ctx = env.install_ctx();
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();

        let commit_guard = MANIFEST_WRITE_LOCK.lock().await;
        let ctx_first = env.install_ctx();
        let ctx_second = env.install_ctx();
        let first = tokio::spawn(async move { install_project(&ctx_first, "A", None).await });
        let second = tokio::spawn(async move { install_project(&ctx_second, "A", None).await });
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        drop(commit_guard);

        let first = first
            .await
            .unwrap()
            .expect("первая параллельная установка не должна падать");
        let second = second
            .await
            .unwrap()
            .expect("вторая параллельная установка не должна падать");

        assert_eq!(first.installed, vec!["A.jar".to_string()]);
        assert_eq!(second.installed, vec!["A.jar".to_string()]);
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("jar на диске"),
            jar_a
        );
        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert_eq!(
            manifest.mods.len(),
            1,
            "двойная установка одного мода не должна дублировать запись"
        );
        let entry = manifest.mods.get("A").expect("запись A");
        assert_eq!(entry.sha1, sha1_hex(&jar_a));
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging-файлы параллельных установок должны уйти при коммите"
        );
    }

    #[tokio::test]
    async fn failed_rename_commit_removes_staging_file() {
        let mut env = ModrinthEnv::acquire("modrinth_rename_fail_cleanup").await;

        let jar_a = b"mod a jar".to_vec();
        let version_a = a_version(&env, &jar_a, json!([]));
        mock_version_env(&mut env, version_a, &jar_a).await;

        let ctx = env.install_ctx();
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
        tokio::fs::create_dir(ctx.mods_dir.join("A.jar"))
            .await
            .expect("каталог на месте jar блокирует rename");

        let result = install_project(&ctx, "A", None).await;

        let error = result.expect_err("rename поверх каталога должен валить установку");
        assert!(
            error.to_string().contains("переместить"),
            "ошибка должна указывать на неудачный перенос файла: {error:#}"
        );
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging-файл должен быть удалён после неудачного rename"
        );
    }

    #[tokio::test]
    async fn failed_rename_commit_rolls_back_renamed_files_and_manifest() {
        let mut env = ModrinthEnv::acquire("modrinth_rename_fail_partial").await;

        let jar_a = b"mod a jar".to_vec();
        let jar_b = b"mod b jar".to_vec();
        mock_dependency_chain(&mut env, &jar_a, &jar_b).await;

        let ctx = env.install_ctx();
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
        tokio::fs::create_dir(ctx.mods_dir.join("B.jar"))
            .await
            .expect("каталог на месте jar зависимости блокирует rename");

        let result = install_project(&ctx, "A", None).await;
        let error = result.expect_err("rename поверх каталога должен валить установку");
        assert!(
            error.to_string().contains("переместить"),
            "ошибка должна указывать на неудачный перенос файла: {error:#}"
        );

        assert!(
            !ctx.mods_dir.join("A.jar").exists(),
            "файл, перенесённый до сбойного элемента, должен быть убран при откате"
        );
        assert!(
            ctx.mods_dir.join("B.jar").is_dir(),
            "блокирующий каталог не трогается откатом"
        );
        assert_eq!(
            mods_dir_file_names(&ctx),
            vec!["B.jar".to_string()],
            "в mods/ не должно остаться файлов неудавшейся установки"
        );
        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert!(
            manifest.mods.is_empty(),
            "манифест должен вернуться к пустому состоянию до установки"
        );
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging-файлы должны быть убраны после сбоя коммита"
        );
    }

    #[tokio::test]
    async fn failed_rename_commit_reverts_update_entry_and_keeps_displaced_file() {
        let mut env = ModrinthEnv::acquire("modrinth_rename_fail_displaced").await;
        let (ctx, jar_v1, _jar_v2) =
            setup_installed_version_update(&mut env, Some("A-2.0.0.jar")).await;
        tokio::fs::create_dir(ctx.mods_dir.join("A-2.0.0.jar"))
            .await
            .expect("каталог на месте нового jar блокирует rename");

        let result = install_project(&ctx, "A", None).await;
        let error = result.expect_err("rename поверх каталога должен валить установку");
        assert!(
            error.to_string().contains("переместить"),
            "ошибка должна указывать на неудачный перенос файла: {error:#}"
        );

        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert_eq!(manifest.mods.len(), 1);
        let entry = manifest.mods.get("A").expect("запись A");
        assert_eq!(
            entry.version_number, "1.0.0",
            "запись манифеста откатывается к прежней версии"
        );
        assert_eq!(entry.filename, "A.jar");
        assert_eq!(entry.sha1, sha1_hex(&jar_v1));
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("прежний jar на месте"),
            jar_v1,
            "вытесненный файл прежней версии не должен удаляться при сбое rename"
        );
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging-файлы должны быть убраны после сбоя коммита"
        );
    }

    #[tokio::test]
    async fn failed_update_rename_of_second_mod_rolls_back_both_updates() {
        let mut env = ModrinthEnv::acquire("modrinth_rename_fail_two_updates").await;

        let jar_a1 = b"mod a v1".to_vec();
        let jar_b1 = b"mod b v1".to_vec();
        let jar_a2 = b"mod a v2".to_vec();
        let jar_b2 = b"mod b v2".to_vec();

        let version_a1 = with_filename(
            jar_version(
                &env,
                "verA1",
                "A",
                "1.0.0",
                "a-1.0.0.jar",
                &jar_a1,
                required_dep("B", Some("verB1")),
            ),
            "A-1.0.0.jar",
        );
        let version_b1 = with_filename(
            jar_version(
                &env,
                "verB1",
                "B",
                "1.0.0",
                "b-1.0.0.jar",
                &jar_b1,
                json!([]),
            ),
            "B-1.0.0.jar",
        );
        let version_a2 = with_filename(
            jar_version(
                &env,
                "verA2",
                "A",
                "2.0.0",
                "a-2.0.0.jar",
                &jar_a2,
                required_dep("B", Some("verB2")),
            ),
            "A-2.0.0.jar",
        );
        let version_b2 = with_filename(
            jar_version(
                &env,
                "verB2",
                "B",
                "2.0.0",
                "b-2.0.0.jar",
                &jar_b2,
                json!([]),
            ),
            "B-2.0.0.jar",
        );

        mock_project_versions(&mut env, "A", &[version_a1]).await;
        mock_single_version(&mut env, "verB1", &version_b1).await;
        mock_projects_list(&mut env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        mock_cdn_jar(&mut env, "/cdn/a-1.0.0.jar", &jar_a1).await;
        mock_cdn_jar(&mut env, "/cdn/b-1.0.0.jar", &jar_b1).await;

        let ctx = env.install_ctx();
        install_project(&ctx, "A", None)
            .await
            .expect("первая установка A и B");
        assert_eq!(
            mods_dir_file_names(&ctx),
            vec!["A-1.0.0.jar".to_string(), "B-1.0.0.jar".to_string()]
        );

        clear_response_cache_for_tests();
        mock_project_versions(&mut env, "A", &[version_a2]).await;
        mock_single_version(&mut env, "verB2", &version_b2).await;
        mock_projects_list(&mut env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        mock_cdn_jar(&mut env, "/cdn/a-2.0.0.jar", &jar_a2).await;
        mock_cdn_jar(&mut env, "/cdn/b-2.0.0.jar", &jar_b2).await;
        tokio::fs::create_dir(ctx.mods_dir.join("B-2.0.0.jar"))
            .await
            .expect("каталог на месте нового jar B блокирует rename");

        let result = install_project(&ctx, "A", None).await;
        let error = result.expect_err("rename второго мода должен валить обновление");
        assert!(
            error.to_string().contains("переместить"),
            "ошибка должна указывать на неудачный перенос файла: {error:#}"
        );

        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert_eq!(
            manifest.mods.len(),
            2,
            "в манифесте должны остаться только записи обоих модов"
        );
        let entry_a = manifest.mods.get("A").expect("запись A");
        assert_eq!(
            entry_a.version_number, "1.0.0",
            "обновление A откатывается к прежней версии"
        );
        assert_eq!(entry_a.filename, "A-1.0.0.jar");
        assert_eq!(entry_a.sha1, sha1_hex(&jar_a1));
        let entry_b = manifest.mods.get("B").expect("запись B");
        assert_eq!(
            entry_b.version_number, "1.0.0",
            "обновление B откатывается к прежней версии"
        );
        assert_eq!(entry_b.filename, "B-1.0.0.jar");
        assert_eq!(entry_b.sha1, sha1_hex(&jar_b1));

        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A-1.0.0.jar")).expect("старый jar A"),
            jar_a1
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("B-1.0.0.jar")).expect("старый jar B"),
            jar_b1
        );
        assert!(
            !ctx.mods_dir.join("A-2.0.0.jar").exists(),
            "новый jar A должен быть убран при откате"
        );
        assert!(
            ctx.mods_dir.join("B-2.0.0.jar").is_dir(),
            "блокирующий каталог не трогается откатом"
        );
        assert_eq!(
            mods_dir_file_names(&ctx),
            vec![
                "A-1.0.0.jar".to_string(),
                "B-1.0.0.jar".to_string(),
                "B-2.0.0.jar".to_string()
            ],
            "в mods/ остаются только старые версии модов без дубликатов"
        );
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging- и резервные .part файлы должны быть убраны после отката"
        );
    }

    #[tokio::test]
    async fn failed_update_rename_restores_overwritten_same_name_file() {
        let mut env = ModrinthEnv::acquire("modrinth_rename_fail_same_name").await;

        let jar_a1 = b"mod a v1".to_vec();
        let jar_b1 = b"mod b v1".to_vec();
        let jar_a2 = b"mod a v2".to_vec();
        let jar_b2 = b"mod b v2".to_vec();

        let version_a1 = with_filename(
            jar_version(
                &env,
                "verA1",
                "A",
                "1.0.0",
                "a-1.0.0.jar",
                &jar_a1,
                required_dep("B", Some("verB1")),
            ),
            "A.jar",
        );
        let version_b1 = with_filename(
            jar_version(
                &env,
                "verB1",
                "B",
                "1.0.0",
                "b-1.0.0.jar",
                &jar_b1,
                json!([]),
            ),
            "B.jar",
        );
        let version_a2 = with_filename(
            jar_version(
                &env,
                "verA2",
                "A",
                "2.0.0",
                "a-2.0.0.jar",
                &jar_a2,
                required_dep("B", Some("verB2")),
            ),
            "A.jar",
        );
        let version_b2 = with_filename(
            jar_version(
                &env,
                "verB2",
                "B",
                "2.0.0",
                "b-2.0.0.jar",
                &jar_b2,
                json!([]),
            ),
            "B-2.0.0.jar",
        );

        mock_project_versions(&mut env, "A", &[version_a1]).await;
        mock_single_version(&mut env, "verB1", &version_b1).await;
        mock_projects_list(&mut env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        mock_cdn_jar(&mut env, "/cdn/a-1.0.0.jar", &jar_a1).await;
        mock_cdn_jar(&mut env, "/cdn/b-1.0.0.jar", &jar_b1).await;

        let ctx = env.install_ctx();
        install_project(&ctx, "A", None)
            .await
            .expect("первая установка A и B");
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("jar A v1"),
            jar_a1
        );

        clear_response_cache_for_tests();
        mock_project_versions(&mut env, "A", &[version_a2]).await;
        mock_single_version(&mut env, "verB2", &version_b2).await;
        mock_projects_list(&mut env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        mock_cdn_jar(&mut env, "/cdn/a-2.0.0.jar", &jar_a2).await;
        mock_cdn_jar(&mut env, "/cdn/b-2.0.0.jar", &jar_b2).await;
        tokio::fs::create_dir(ctx.mods_dir.join("B-2.0.0.jar"))
            .await
            .expect("каталог на месте нового jar B блокирует rename");

        let result = install_project(&ctx, "A", None).await;
        assert!(
            result.is_err(),
            "rename второго мода должен валить обновление"
        );

        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("jar A v1 восстановлен"),
            jar_a1,
            "перезаписанный файл с тем же именем должен вернуться к содержимому прежней версии"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("B.jar")).expect("старый jar B"),
            jar_b1
        );
        assert_eq!(
            manifest_entry_of(&ctx, "A").await.version_number,
            "1.0.0",
            "манифест остаётся на старой версии A"
        );
        assert_eq!(
            manifest_entry_of(&ctx, "B").await.version_number,
            "1.0.0",
            "манифест остаётся на старой версии B"
        );
        assert!(part_files_in(&ctx.mods_dir).is_empty());
    }

    #[tokio::test]
    async fn failed_update_download_keeps_previous_jar() {
        let mut env = ModrinthEnv::acquire("modrinth_update_net_fail").await;

        let jar_v1 = b"mod a v1".to_vec();
        let version_v1 = jar_version(&env, "ver1", "A", "1.0.0", "a.jar", &jar_v1, json!([]));
        let version_v2 = jar_version(&env, "ver2", "A", "2.0.0", "a.jar", b"mod a v2", json!([]));

        let ctx = install_first_version(&mut env, version_v1, &jar_v1).await;

        clear_response_cache_for_tests();
        mock_version_list(&mut env, version_v2).await;
        env.server
            .mock("GET", "/cdn/a.jar")
            .with_status(404)
            .create_async()
            .await;

        let result = install_project(&ctx, "A", None).await;
        assert!(
            result.is_err(),
            "сбой сети при обновлении должен давать ошибку"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("старый jar на месте"),
            jar_v1,
            "обрыв сети после precheck не должен оставлять пользователя без работавшего jar"
        );
        assert_eq!(
            manifest_entry_of(&ctx, "A").await.version_number,
            "1.0.0",
            "манифест остаётся на старой версии"
        );
    }

    #[tokio::test]
    async fn install_retries_transient_cdn_failure() {
        let mut env = ModrinthEnv::acquire("modrinth_install_retry").await;

        let jar_a = b"mod a jar".to_vec();
        let version_a = a_version(&env, &jar_a, json!([]));
        mock_version_list(&mut env, version_a).await;

        let transient_mock = env
            .server
            .mock("GET", "/cdn/a.jar")
            .with_status(503)
            .expect(1)
            .create_async()
            .await;
        env.server
            .mock("GET", "/cdn/a.jar")
            .with_status(200)
            .with_body(jar_a.clone())
            .create_async()
            .await;

        let ctx = env.install_ctx();
        let report = install_project(&ctx, "A", None)
            .await
            .expect("транзиентный сбой CDN не должен валить установку");

        transient_mock.assert_async().await;
        assert_eq!(report.installed, vec!["A.jar".to_string()]);
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("jar после ретрая"),
            jar_a
        );
    }

    #[tokio::test]
    async fn install_rejects_oversized_download() {
        let mut env = ModrinthEnv::acquire("modrinth_install_size_limit").await;

        let jar_a = b"unexpectedly long jar body".to_vec();
        let version_a = version_json(
            "verA",
            "A",
            "1.0.0",
            format!("{}/cdn/a.jar", env.server.url()),
            sha1_hex(&jar_a),
            2,
            json!([]),
        );
        mock_version_list(&mut env, version_a).await;
        env.server
            .mock("GET", "/cdn/a.jar")
            .with_status(200)
            .with_body(jar_a.clone())
            .create_async()
            .await;

        let ctx = env.install_ctx();
        let result = install_project(&ctx, "A", None).await;

        let error = result.expect_err("заявленный размер должен ограничивать скачивание");
        assert!(
            error.to_string().contains("превысил ожидаемый"),
            "ошибка должна называть превышение размера: {error:#}"
        );
        assert!(!ctx.mods_dir.join("A.jar").exists());
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "временные файлы превышенного размера должны быть убраны"
        );
        assert!(load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста")
            .mods
            .is_empty());
    }

    #[tokio::test]
    async fn install_cleans_partial_download_on_failure() {
        let mut env = ModrinthEnv::acquire("modrinth_install_partial_fail").await;

        let jar_a = b"mod a jar".to_vec();
        let jar_c = b"mod c jar".to_vec();
        let version_a = a_version(&env, &jar_a, required_dep("B", None));
        let version_b = jar_version(
            &env,
            "verB",
            "B",
            "0.2.0",
            "b.jar",
            b"mod b jar",
            required_dep("C", None),
        );
        let version_c = jar_version(&env, "verC", "C", "0.3.0", "c.jar", &jar_c, json!([]));

        for (path, version) in [("A", version_a), ("B", version_b), ("C", version_c)] {
            mock_project_versions(&mut env, path, &[version]).await;
        }
        mock_projects_list(&mut env, &[("A", "Mod A"), ("B", "Mod B"), ("C", "Mod C")]).await;
        mock_cdn_jar(&mut env, "/cdn/a.jar", &jar_a).await;
        env.server
            .mock("GET", "/cdn/b.jar")
            .with_status(404)
            .expect(1)
            .create_async()
            .await;
        mock_cdn_jar(&mut env, "/cdn/c.jar", &jar_c).await;

        let ctx = env.install_ctx();
        let result = install_project(&ctx, "A", None).await;
        assert!(
            result.is_err(),
            "отказ одного файла должен валить установку"
        );

        assert!(
            mods_dir_file_names(&ctx).is_empty(),
            "успешно скачанные файлы неудавшейся установки не должны оставаться orphan'ами"
        );
        assert!(load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста")
            .mods
            .is_empty());
    }

    #[tokio::test]
    async fn partial_failure_keeps_file_of_tracked_project() {
        let mut env = ModrinthEnv::acquire("modrinth_partial_tracked").await;

        let jar_v1 = b"mod a v1".to_vec();
        let jar_v2 = b"mod a v2".to_vec();
        let version_v2 = jar_version(
            &env,
            "ver2",
            "A",
            "2.0.0",
            "a.jar",
            &jar_v2,
            required_dep("B", None),
        );
        let version_b = jar_version(&env, "verB", "B", "0.2.0", "b.jar", b"mod b jar", json!([]));

        mock_project_versions(&mut env, "A", &[version_v2]).await;
        mock_project_versions(&mut env, "B", &[version_b]).await;
        mock_projects_list(&mut env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        mock_cdn_jar(&mut env, "/cdn/a.jar", &jar_v2).await;
        env.server
            .mock("GET", "/cdn/b.jar")
            .with_status(404)
            .expect(1)
            .create_async()
            .await;

        let ctx = env.install_ctx();
        let tracked = manifest_entry("A", &sha1_hex(&jar_v1), "ver1", "1.0.0");
        seed_mod_manifest(&ctx, vec![("A", tracked)]).await;
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
        tokio::fs::write(ctx.mods_dir.join("A.jar"), &jar_v1)
            .await
            .unwrap();

        let result = install_project(&ctx, "A", None).await;
        assert!(result.is_err());

        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("старый jar на месте"),
            jar_v1,
            "файл отслеживаемого проекта должен остаться с прежним содержимым: новая версия коммитится только после проверки всех файлов"
        );
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging-файлы неудавшейся установки должны быть убраны"
        );
        assert_eq!(
            manifest_entry_of(&ctx, "A").await.version_number,
            "1.0.0",
            "манифест остаётся в состоянии до установки"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn install_fails_cleanly_when_manifest_save_fails() {
        let mut env = ModrinthEnv::acquire("modrinth_install_save_fail").await;

        let jar_v1 = b"mod a v1".to_vec();
        let jar_v2 = b"mod a v2".to_vec();
        let version_v1 = jar_version(&env, "ver1", "A", "1.0.0", "a.jar", &jar_v1, json!([]));
        let version_v2 = jar_version(&env, "ver2", "A", "2.0.0", "a.jar", &jar_v2, json!([]));

        let ctx = install_first_version(&mut env, version_v1, &jar_v1).await;

        clear_response_cache_for_tests();
        mock_version_env(&mut env, version_v2, &jar_v2).await;

        set_dir_permissions(env.project_dir().as_path(), 0o555);
        let result = install_project(&ctx, "A", None).await;
        set_dir_permissions(env.project_dir().as_path(), 0o755);

        let error = result.expect_err("сбой сохранения манифеста должен валить установку");
        assert!(
            error.to_string().contains("манифест"),
            "ошибка должна указывать на сохранение манифеста: {error:#}"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A.jar")).expect("старый jar на месте"),
            jar_v1,
            "при сбое сохранения манифеста файл мода должен остаться прежним: rename-коммит идёт после записи манифеста"
        );
        assert_eq!(
            manifest_entry_of(&ctx, "A").await.version_number,
            "1.0.0",
            "манифест на диске остаётся прежним"
        );
        assert!(
            part_files_in(&ctx.mods_dir).is_empty(),
            "staging-файлы должны быть убраны после сбоя коммита"
        );
    }

    #[tokio::test]
    async fn install_keeps_file_tracked_by_other_project() {
        let mut env = ModrinthEnv::acquire("modrinth_displace_foreign").await;

        let jar_old_b = b"shared file of mod b".to_vec();
        let jar_a2 = b"mod a v2".to_vec();
        let mut version_a2 = version_json(
            "verA2",
            "A",
            "2.0.0",
            format!("{}/cdn/a2.jar", env.server.url()),
            sha1_hex(&jar_a2),
            jar_a2.len() as u64,
            json!([]),
        );
        version_a2["files"][0]["filename"] = json!("A-2.0.0.jar");

        mock_version_env(&mut env, version_a2, &jar_a2).await;

        let ctx = env.install_ctx();
        let mut entry_a = manifest_entry("A", "hash-a-old", "verA1", "1.0.0");
        entry_a.filename = "shared.jar".to_string();
        let mut entry_b = manifest_entry("B", &sha1_hex(&jar_old_b), "verB1", "2.0.0");
        entry_b.filename = "shared.jar".to_string();
        seed_mod_manifest(&ctx, vec![("A", entry_a), ("B", entry_b)]).await;
        tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
        tokio::fs::write(ctx.mods_dir.join("shared.jar"), &jar_old_b)
            .await
            .unwrap();

        install_project(&ctx, "A", None)
            .await
            .expect("установка новой версии A");

        assert_eq!(
            std::fs::read(ctx.mods_dir.join("shared.jar")).expect("файл проекта B"),
            jar_old_b,
            "файл, отслеживаемый другим project_id, не должен удаляться при вытеснении"
        );
        assert_eq!(
            std::fs::read(ctx.mods_dir.join("A-2.0.0.jar")).expect("новый jar A"),
            jar_a2
        );
        let manifest = load_manifest(&ctx.manifest_path)
            .await
            .expect("чтение манифеста");
        assert_eq!(
            manifest.mods.get("A").expect("запись A").filename,
            "A-2.0.0.jar"
        );
        assert_eq!(
            manifest.mods.get("B").expect("запись B").filename,
            "shared.jar"
        );
        assert_eq!(
            manifest.mods.get("B").expect("запись B").version_number,
            "2.0.0"
        );
    }
}
