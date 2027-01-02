use anyhow::Result;
use futures::stream::{self, StreamExt};
use serde::Serialize;
use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};

use crate::log_err;
use crate::log_info;
use crate::utils::download_file::{download_file, file_sha1};
use crate::utils::errors::LauncherError;
use crate::utils::install_manifest::{
    load_install_manifest, manifest_lock, merge_installed, save_install_manifest, InstallManifest,
};
use crate::utils::semaphore::{semaphore_core, SemaphoreInfo};
use crate::utils::step_events::{StepChannel, StepHandle};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HashKind {
    Sha1,
}

impl HashKind {
    pub async fn matches(&self, path: &Path, expected: &str) -> Result<bool> {
        Ok(file_sha1(path).await?.eq_ignore_ascii_case(expected))
    }
}

#[derive(Clone, Debug)]
pub enum TargetDownload {
    Url(String),
    LauncherServer { key: String },
}

#[derive(Clone, Debug)]
pub struct IntegrityTarget {
    pub rel_path: PathBuf,
    pub hash: String,
    pub hash_kind: HashKind,
    pub download: TargetDownload,
}

impl IntegrityTarget {
    pub fn sha1_url(rel_path: PathBuf, hash: &str, url: String) -> Self {
        Self {
            rel_path,
            hash: hash.to_string(),
            hash_kind: HashKind::Sha1,
            download: TargetDownload::Url(url),
        }
    }

    pub fn sha1_launcher(key: &str, hash: &str) -> Self {
        Self {
            rel_path: PathBuf::from(key),
            hash: hash.to_string(),
            hash_kind: HashKind::Sha1,
            download: TargetDownload::LauncherServer {
                key: key.to_string(),
            },
        }
    }
}

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityReport {
    pub total: u64,
    pub broken: u64,
    pub repaired: u64,
    pub missing: u64,
    pub failed: Vec<String>,
}

impl IntegrityReport {
    pub fn merge(&mut self, other: IntegrityReport) {
        self.total += other.total;
        self.broken += other.broken;
        self.repaired += other.repaired;
        self.missing += other.missing;
        self.failed.extend(other.failed);
    }
}

struct ScanOutcome {
    broken: Vec<IntegrityTarget>,
    missing: u64,
    failed: Vec<String>,
}

const MAX_CONCURRENT_HASHES: usize = 8;

enum ScanItem {
    Intact,
    Broken {
        target: IntegrityTarget,
        missing: bool,
    },
    Unreadable(IntegrityTarget),
}

async fn scan_targets<H, Fut>(
    base_path: &Path,
    step: &StepHandle,
    targets: Vec<IntegrityTarget>,
    mut expected_hash: impl FnMut(&IntegrityTarget) -> Option<String>,
    hash_matches: H,
) -> ScanOutcome
where
    H: Fn(HashKind, PathBuf, String) -> Fut + Send + Sync,
    Fut: Future<Output = Result<bool>> + Send,
{
    let planned: Vec<(IntegrityTarget, Option<String>)> = targets
        .into_iter()
        .map(|target| {
            let expected = expected_hash(&target);
            (target, expected)
        })
        .collect();

    let base_path = base_path.to_path_buf();
    let step = step.clone();
    let hash_matches = &hash_matches;

    let outcomes = stream::iter(planned)
        .map(|(target, expected)| {
            let file_path = base_path.join(&target.rel_path);
            let step = step.clone();
            async move {
                let outcome = if !file_path.exists() {
                    ScanItem::Broken {
                        target,
                        missing: true,
                    }
                } else {
                    match expected.as_deref() {
                        None | Some("") => ScanItem::Intact,
                        Some(expected) => {
                            match hash_matches(
                                target.hash_kind,
                                file_path.clone(),
                                expected.to_string(),
                            )
                            .await
                            {
                                Ok(true) => ScanItem::Intact,
                                Ok(false) => {
                                    let _ = tokio::fs::remove_file(&file_path).await;
                                    ScanItem::Broken {
                                        target,
                                        missing: false,
                                    }
                                }
                                Err(e) => {
                                    log_err!("Не удалось прочитать файл {:?}: {}", file_path, e);
                                    ScanItem::Unreadable(target)
                                }
                            }
                        }
                    }
                };
                step.inc();
                outcome
            }
        })
        .buffered(MAX_CONCURRENT_HASHES)
        .collect::<Vec<ScanItem>>()
        .await;

    let mut broken: Vec<IntegrityTarget> = Vec::new();
    let mut missing: u64 = 0;
    let mut failed: Vec<String> = Vec::new();

    for outcome in outcomes {
        match outcome {
            ScanItem::Intact => {}
            ScanItem::Broken {
                target,
                missing: is_missing,
            } => {
                if is_missing {
                    missing += 1;
                }
                broken.push(target);
            }
            ScanItem::Unreadable(target) => {
                failed.push(target.rel_path.to_string_lossy().into_owned());
            }
        }
    }

    ScanOutcome {
        broken,
        missing,
        failed,
    }
}

async fn download_targets<F, Fut>(
    base_path: &Path,
    step: &StepHandle,
    targets: Vec<IntegrityTarget>,
    download_fn: F,
) -> Vec<(IntegrityTarget, Result<(), anyhow::Error>)>
where
    F: Fn(String, PathBuf) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), anyhow::Error>> + Send + 'static,
{
    let semaphore_info: Vec<SemaphoreInfo> = targets
        .iter()
        .map(|t| SemaphoreInfo {
            url: match &t.download {
                TargetDownload::Url(url) => url.clone(),
                TargetDownload::LauncherServer { key } => key.clone(),
            },
            dest: t.rel_path.clone(),
        })
        .collect();

    let step_counter = step.clone();
    let futures = semaphore_core(
        base_path.to_path_buf(),
        semaphore_info,
        download_fn,
        Some(move |_: &str| step_counter.inc()),
    );
    let results = futures::future::join_all(futures).await;

    targets.into_iter().zip(results).collect()
}

enum DownloadCheck<'a> {
    Reverify,
    RecordHash { installed: &'a mut InstallManifest },
}

async fn settle_results(
    base_path: &Path,
    results: Vec<(IntegrityTarget, Result<(), anyhow::Error>)>,
    mut failed: Vec<String>,
    mut check: DownloadCheck<'_>,
) -> (u64, Vec<String>) {
    let mut repaired: u64 = 0;

    for (target, result) in results {
        let file_path = base_path.join(&target.rel_path);
        let ok = match &mut check {
            DownloadCheck::Reverify => match result {
                Err(e) => {
                    log_err!(
                        "[integrity] Не удалось восстановить {:?}: {:?}",
                        file_path,
                        e
                    );
                    false
                }
                Ok(()) if target.hash.is_empty() => true,
                Ok(()) => match target.hash_kind.matches(&file_path, &target.hash).await {
                    Ok(true) => true,
                    Ok(false) => {
                        log_err!(
                            "[integrity] Восстановленный файл не прошёл проверку хеша: {:?}",
                            file_path
                        );
                        false
                    }
                    Err(e) => {
                        log_err!(
                            "[integrity] Не удалось проверить восстановленный файл {:?}: {}",
                            file_path,
                            e
                        );
                        false
                    }
                },
            },
            DownloadCheck::RecordHash { installed } => {
                if let Err(e) = result {
                    log_err!("Не удалось скачать {:?}: {:?}", file_path, e);
                    false
                } else {
                    match file_sha1(&file_path).await {
                        Ok(hash) => {
                            if !target.hash.is_empty() && !hash.eq_ignore_ascii_case(&target.hash) {
                                let _ = tokio::fs::remove_file(&file_path).await;
                                log_err!(
                                    "Скачанный файл не соответствует хешу {:?}: ожидается {}, получен {}",
                                    file_path,
                                    target.hash,
                                    hash
                                );
                                false
                            } else {
                                if target.hash.is_empty() {
                                    merge_installed(
                                        installed,
                                        &target.rel_path.to_string_lossy(),
                                        &hash,
                                    );
                                }
                                true
                            }
                        }
                        Err(e) => {
                            log_err!("Не удалось вычислить хеш {:?}: {}", file_path, e);
                            false
                        }
                    }
                }
            }
        };

        if ok {
            repaired += 1;
        } else {
            failed.push(target.rel_path.to_string_lossy().into_owned());
        }
    }

    (repaired, failed)
}

pub async fn check_integrity<F, Fut>(
    base_path: &Path,
    targets: Vec<IntegrityTarget>,
    step_id: &'static str,
    step_label: &str,
    download_fn: F,
) -> Result<IntegrityReport>
where
    F: Fn(String, PathBuf) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), anyhow::Error>> + Send + 'static,
{
    let step = StepHandle::start_channel(StepChannel::Integrity, step_id, step_label);
    let total = targets.len() as u64;
    step.set_total(total);

    let ScanOutcome {
        broken,
        missing,
        failed,
    } = scan_targets(
        base_path,
        &step,
        targets,
        |target| {
            if target.hash.is_empty() {
                None
            } else {
                Some(target.hash.clone())
            }
        },
        |kind, path, expected| async move { kind.matches(&path, &expected).await },
    )
    .await;

    if broken.is_empty() {
        if failed.is_empty() {
            step.finish(true);
        } else {
            step.fail(format!("Не удалось прочитать файлы: {}", failed.len()));
        }
        return Ok(IntegrityReport {
            total,
            missing,
            failed,
            ..IntegrityReport::default()
        });
    }

    let broken_count = broken.len() as u64;
    step.detail("Восстановление повреждённых файлов");
    step.set_total(broken_count);

    let results = download_targets(base_path, &step, broken, download_fn).await;

    if crate::state::launch_state::is_launch_cancelled() {
        step.fail("Загрузка отменена");
        return Err(LauncherError::Cancelled.into());
    }

    let (repaired, failed) =
        settle_results(base_path, results, failed, DownloadCheck::Reverify).await;

    if failed.is_empty() {
        step.finish(false);
    } else {
        step.fail(format!("Не удалось восстановить файлы: {}", failed.len()));
    }

    log_info!(
        "[integrity] Проверено: {}, повреждено: {}, восстановлено: {}, ошибок: {}",
        total,
        broken_count,
        repaired,
        failed.len()
    );

    Ok(IntegrityReport {
        total,
        broken: broken_count,
        repaired,
        missing,
        failed,
    })
}

async fn persist_install_manifest(project_name: &str, manifest: &InstallManifest) -> Result<()> {
    save_install_manifest(project_name, manifest)
        .await
        .map_err(|e| {
            LauncherError::DiskIo(format!(
                "Не удалось сохранить манифест установленных файлов: {e:#}"
            ))
        })?;
    Ok(())
}

async fn load_install_manifest_strict(project_name: &str) -> Result<InstallManifest> {
    load_install_manifest(project_name).await.map_err(|e| {
        LauncherError::ManifestParse(format!(
            "Не удалось загрузить манифест установленных файлов: {e:#}"
        ))
        .into()
    })
}

pub async fn ensure_files(
    step: &StepHandle,
    base_path: &Path,
    project_name: &str,
    targets: Vec<IntegrityTarget>,
) -> Result<IntegrityReport> {
    if targets.is_empty() {
        return Ok(IntegrityReport::default());
    }

    let manifest_mutex = manifest_lock(project_name).await;
    let _manifest_guard = manifest_mutex.lock().await;
    let mut installed = load_install_manifest_strict(project_name).await?;
    let source_hashed: HashSet<String> = targets
        .iter()
        .filter(|target| !target.hash.is_empty())
        .map(|target| target.rel_path.to_string_lossy().into_owned())
        .collect();
    let manifest_len = installed.files.len();
    installed
        .files
        .retain(|rel_path, _| !source_hashed.contains(rel_path));
    let pruned = manifest_len != installed.files.len();
    let total = targets.len() as u64;
    step.set_total(total);

    let ScanOutcome {
        broken,
        missing: _,
        failed,
    } = scan_targets(
        base_path,
        step,
        targets,
        |target| {
            if !target.hash.is_empty() {
                return Some(target.hash.clone());
            }
            installed
                .files
                .get(&target.rel_path.to_string_lossy().into_owned())
                .cloned()
        },
        |kind, path, expected| async move { kind.matches(&path, &expected).await },
    )
    .await;

    if broken.is_empty() {
        if pruned {
            persist_install_manifest(project_name, &installed).await?;
        }
        log_info!("[install] Все файлы на месте: {}", total);
        return Ok(IntegrityReport {
            total,
            failed,
            ..IntegrityReport::default()
        });
    }

    let broken_count = broken.len() as u64;
    step.detail(&format!("Скачивание файлов: {}", broken_count));
    step.set_total(broken_count);

    let results = download_targets(base_path, step, broken, |url, dest| async move {
        download_file(&url, &dest).await
    })
    .await;

    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }

    let (repaired, failed) = settle_results(
        base_path,
        results,
        failed,
        DownloadCheck::RecordHash {
            installed: &mut installed,
        },
    )
    .await;

    if failed.is_empty() {
        persist_install_manifest(project_name, &installed).await?;
    } else if let Err(e) = persist_install_manifest(project_name, &installed).await {
        log_err!("[install] Не удалось сохранить манифест установленных файлов: {e:#}");
    }

    log_info!(
        "[install] Проверено: {}, скачано: {}, ошибок: {}",
        total,
        repaired,
        failed.len()
    );

    Ok(IntegrityReport {
        total,
        broken: broken_count,
        repaired,
        missing: 0,
        failed,
    })
}

pub(crate) fn settle_install_step(step: StepHandle, report: &IntegrityReport) -> Result<()> {
    if !report.failed.is_empty() {
        let message = format!("Не удалось скачать файлы: {}", report.failed.len());
        step.fail(message.clone());
        return Err(anyhow::Error::msg(message));
    }
    step.finish(report.broken == 0);
    Ok(())
}

pub async fn record_installed_hash(
    project_name: &str,
    base_path: &Path,
    rel_path: &Path,
) -> Result<()> {
    let file_path = base_path.join(rel_path);
    if !file_path.exists() {
        return Err(LauncherError::DiskIo(format!("Файл не существует: {file_path:?}")).into());
    }
    let hash = file_sha1(&file_path).await?;
    let manifest_mutex = manifest_lock(project_name).await;
    let _manifest_guard = manifest_mutex.lock().await;
    let mut manifest = load_install_manifest_strict(project_name).await?;
    merge_installed(&mut manifest, &rel_path.to_string_lossy(), &hash);
    persist_install_manifest(project_name, &manifest).await
}

#[cfg(test)]
mod tests;
