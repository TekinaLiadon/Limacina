use anyhow::Result;
use async_trait::async_trait;
use futures::future::BoxFuture;
use std::path::{Path, PathBuf};

use crate::{
    log_err, log_info,
    minecraft::{
        manifest::get_manifest_version,
        vanilla::{
            download::{
                extract_natives_phase, preflight_asset_disk_space, read_asset_index,
                VanillaPhaseInfo, PHASE_ASSET_INDEX,
            },
            manifest::load_vanilla_index,
            pipeline::{run_vanilla_phases, VanillaPhaseExecutor},
            structs::{AssetIndexContent, VersionDetailsManifest},
        },
    },
    state::dto::ProjectConfig,
    step_try,
    utils::{
        download_file::download_file,
        env_info::project_dir,
        errors::LauncherError,
        integrity::{check_integrity, IntegrityReport, IntegrityTarget},
        semaphore::boxed_download_fn,
        step_events::{StepChannel, StepHandle},
    },
};

pub async fn load_version_manifest(project: &ProjectConfig) -> Result<VersionDetailsManifest> {
    let versions = load_vanilla_index().await.map_err(|e| {
        LauncherError::GameDownload(format!(
            "Не удалось загрузить индекс манифеста версий: {e:#}"
        ))
    })?;

    let manifest = get_manifest_version(&project.mc_version, versions)
        .await
        .map_err(|e| {
            LauncherError::GameDownload(format!("Не удалось получить манифест версии: {e:#}"))
        })?;
    Ok(manifest)
}

fn url_download_fn(
) -> impl Fn(String, PathBuf) -> BoxFuture<'static, Result<(), anyhow::Error>> + Send + Sync + 'static
{
    boxed_download_fn(|url, dest| async move { download_file(&url, &dest).await })
}

struct IntegrityPhases {
    base_path: PathBuf,
    report: IntegrityReport,
}

#[async_trait]
impl VanillaPhaseExecutor for IntegrityPhases {
    async fn fetch(
        &mut self,
        phase: &'static VanillaPhaseInfo,
        targets: Vec<IntegrityTarget>,
    ) -> Result<()> {
        let report = check_integrity(
            &self.base_path,
            targets,
            phase.id,
            phase.label,
            url_download_fn(),
        )
        .await
        .map_err(|e| {
            LauncherError::GameDownload(format!(
                "Не удалось проверить {}: {e:#}",
                phase.integrity_noun
            ))
        })?;
        self.report.merge(report);
        Ok(())
    }

    async fn natives(
        &mut self,
        mc_version: &str,
        natives_rel: Vec<(PathBuf, Option<Vec<String>>)>,
    ) -> Result<()> {
        let report = check_natives_integrity(&self.base_path, natives_rel, mc_version).await?;
        self.report.merge(report);
        Ok(())
    }

    async fn asset_index(&mut self, target: IntegrityTarget) -> Result<AssetIndexContent> {
        let index_path = self.base_path.join(&target.rel_path);
        let report = check_integrity(
            &self.base_path,
            vec![target],
            PHASE_ASSET_INDEX.id,
            PHASE_ASSET_INDEX.label,
            url_download_fn(),
        )
        .await
        .map_err(|e| {
            LauncherError::GameDownload(format!(
                "Не удалось проверить {}: {e:#}",
                PHASE_ASSET_INDEX.integrity_noun
            ))
        })?;
        let failed_downloads = report.failed.clone();
        self.report.merge(report);
        if !failed_downloads.is_empty() {
            return Err(LauncherError::GameDownload(format!(
                "Не удалось восстановить индекс ассетов: {}",
                failed_downloads.join(", ")
            ))
            .into());
        }

        let asset_index = read_asset_index(&index_path).await.map_err(|e| {
            LauncherError::GameDownload(format!("Не удалось прочитать индекс ассетов: {e:#}"))
        })?;
        preflight_asset_disk_space(&self.base_path, &asset_index).await?;
        Ok(asset_index)
    }
}

pub async fn check_minecraft_integrity(project: &ProjectConfig) -> Result<IntegrityReport> {
    let project_name = project.project_name.clone();

    let manifest_step = StepHandle::start_channel(
        StepChannel::Integrity,
        "mc.manifest",
        "Загрузка манифеста версии",
    );
    let manifest = step_try!(manifest_step, load_version_manifest(project).await);
    manifest_step.finish(false);

    let base_path = project_dir(&project_name, LauncherError::GameDownload)?;

    let mut phases = IntegrityPhases {
        base_path,
        report: IntegrityReport::default(),
    };
    let phases_result = run_vanilla_phases(&mut phases, &manifest).await;
    let report = phases.report;
    log_info!(
        "[integrity] Minecraft {}: проверено {}, повреждено {}, восстановлено {}, ошибок {}",
        project_name,
        report.total,
        report.broken,
        report.repaired,
        report.failed.len()
    );

    if let Err(e) = phases_result {
        if report.failed.is_empty() {
            return Err(e);
        }
        log_err!("[integrity] Конвейер проверки прерван, возвращён частичный отчёт: {e:#}");
    }
    Ok(report)
}

async fn check_natives_integrity(
    base_path: &Path,
    natives_rel: Vec<(PathBuf, Option<Vec<String>>)>,
    mc_version: &str,
) -> Result<IntegrityReport> {
    match extract_natives_phase(StepChannel::Integrity, base_path, natives_rel, mc_version).await {
        Ok(()) => Ok(IntegrityReport {
            total: 1,
            ..IntegrityReport::default()
        }),
        Err(e) => {
            log_err!("[integrity] Не удалось распаковать нативные библиотеки: {e:?}");
            Ok(IntegrityReport {
                total: 1,
                broken: 1,
                failed: vec!["natives".to_string()],
                ..IntegrityReport::default()
            })
        }
    }
}

#[cfg(test)]
mod tests;
