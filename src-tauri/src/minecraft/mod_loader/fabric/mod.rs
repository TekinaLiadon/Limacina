pub mod manifest;
pub mod structs;

use anyhow::Result;
use async_trait::async_trait;

use crate::utils::errors::LauncherError;
use crate::{
    log_info,
    minecraft::{
        manifest::get_manifest_index,
        mod_loader::{
            config::{merge_classpath, require_main_class},
            fabric::{manifest::transform_fabric_manifest, structs::FabricManifest},
            installer::install_version_files,
            manifest::{find_loader_version, latest_version_matching, loader_version_or_err},
        },
        structs::{GameConfig, ModLoader, VersionMod},
        vanilla::config::filter_classpath,
    },
    state::dto::ProjectConfig,
    utils::env_info::ensure_safe_relative_path,
};

const MOD_LOADER_NAME: &str = "fabric";

pub struct Fabric;
#[async_trait]
impl ModLoader for Fabric {
    async fn versions(&self, state: &ProjectConfig) -> Result<Vec<VersionMod>> {
        let version = &state.mc_version;
        ensure_safe_relative_path(version, "версии игры")?;
        let url_manifest = format!("https://meta.fabricmc.net/v2/versions/loader/{}", version);
        let manifest_fabric =
            get_manifest_index::<Vec<FabricManifest>>(MOD_LOADER_NAME, &url_manifest, version)
                .await
                .map_err(|e| {
                    LauncherError::LoaderSetup(format!(
                        "Не удалось загрузить манифест Fabric: {e:#}"
                    ))
                })?;
        let manifest: Vec<VersionMod> =
            transform_fabric_manifest(manifest_fabric).map_err(|e| {
                LauncherError::LoaderSetup(format!(
                    "Не удалось преобразовать манифест Fabric: {e:#}"
                ))
            })?;
        Ok(manifest)
    }
    async fn version_current(
        &self,
        state: &ProjectConfig,
        versions: &[VersionMod],
    ) -> Result<VersionMod> {
        let version = loader_version_or_err(state)?;

        Ok(find_loader_version(versions, version)?.clone())
    }
    async fn latest_version(
        &self,
        _state: &ProjectConfig,
        versions: &[VersionMod],
    ) -> Result<String> {
        latest_version_matching(versions, None).ok_or_else(|| {
            LauncherError::LoaderSetup("Нет доступных версий Fabric".to_string()).into()
        })
    }
    async fn setup(&self, state: &ProjectConfig, manifest: &[VersionMod]) -> Result<()> {
        let target_version = loader_version_or_err(state)?;
        let version_info = find_loader_version(manifest, target_version)?;
        install_version_files(
            state,
            version_info,
            &version_info.library,
            "Установка Fabric".to_string(),
        )
        .await
    }
    async fn config(
        &self,
        state: &ProjectConfig,
        vanilla_config: GameConfig,
        version: &VersionMod,
    ) -> Result<GameConfig> {
        log_info!("Сборка classpath");
        let classpath = filter_classpath(
            merge_classpath(
                &state.project_name,
                &version.id,
                &version.library,
                &vanilla_config.classpath,
            )
            .await?,
        );
        let main_class = require_main_class("Fabric", &version.main_class)?;

        Ok(vanilla_config.with_loader(classpath, main_class))
    }
}

#[cfg(test)]
mod tests;
