use std::path::PathBuf;

use anyhow::Result;
use async_trait::async_trait;

use crate::minecraft::vanilla::download::{
    collect_asset_targets, collect_install_targets, collect_natives_to_extract, VanillaPhaseInfo,
    PHASE_ASSETS, PHASE_CLIENT, PHASE_LIBRARIES,
};
use crate::minecraft::vanilla::structs::{AssetIndexContent, VersionDetailsManifest};
use crate::utils::integrity::IntegrityTarget;

#[async_trait]
pub trait VanillaPhaseExecutor: Send {
    async fn fetch(
        &mut self,
        phase: &'static VanillaPhaseInfo,
        targets: Vec<IntegrityTarget>,
    ) -> Result<()>;

    async fn natives(
        &mut self,
        mc_version: &str,
        natives_rel: Vec<(PathBuf, Option<Vec<String>>)>,
    ) -> Result<()>;

    async fn asset_index(&mut self, target: IntegrityTarget) -> Result<AssetIndexContent>;
}

pub async fn run_vanilla_phases(
    exec: &mut dyn VanillaPhaseExecutor,
    manifest: &VersionDetailsManifest,
) -> Result<()> {
    let targets = collect_install_targets(manifest)?;
    exec.fetch(&PHASE_CLIENT, vec![targets.client]).await?;
    exec.fetch(&PHASE_LIBRARIES, targets.libraries).await?;
    exec.natives(&manifest.id, collect_natives_to_extract(manifest)?)
        .await?;
    let asset_index = exec.asset_index(targets.asset_index).await?;
    let asset_targets = collect_asset_targets(&asset_index)?;
    exec.fetch(&PHASE_ASSETS, asset_targets).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
