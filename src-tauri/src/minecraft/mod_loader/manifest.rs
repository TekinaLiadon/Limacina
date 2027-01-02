use crate::utils::errors::LauncherError;
use anyhow::Result;
use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::fs;

use crate::{
    log_err,
    minecraft::{
        mod_loader::{
            config::{build_loader_config, LoaderConfigOptions, VanillaClientJar},
            installer::setup_loader,
            utils::{maven_to_url, resolve_library_rel_path},
        },
        rules::is_json_rules_allowed,
        structs::{GameConfig, LibraryMod, ModLoader, VersionMod},
    },
    state::dto::ProjectConfig,
    utils::{
        compare_versions,
        download_file::{download_xml, write_atomic},
        env_info::{ensure_safe_relative_path, launcher_path},
        fs_ops::remove_file_if_exists,
    },
};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub time: String,
    pub release_time: String,
    #[serde(rename = "type")]
    pub type_field: String,
    pub main_class: String,
    #[serde(default)]
    pub inherits_from: String,
    #[serde(default)]
    pub logging: Logging,
    #[serde(default)]
    pub arguments: Arguments,
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    pub libraries: Vec<Library>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Logging {}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Value>,
    #[serde(default)]
    pub jvm: Vec<Value>,
}

impl Arguments {
    pub fn game_strings(&self) -> Vec<String> {
        extract_value_strings(&self.game)
    }

    pub fn jvm_strings(&self) -> Vec<String> {
        extract_value_strings(&self.jvm)
    }
}

fn extract_value_strings(values: &[Value]) -> Vec<String> {
    let mut result = Vec::new();
    for v in values {
        match v {
            Value::String(s) => result.push(s.clone()),
            Value::Object(obj) => {
                if let Some(rules) = obj.get("rules").and_then(|r| r.as_array()) {
                    if !is_json_rules_allowed(rules) {
                        continue;
                    }
                }
                if let Some(value) = obj.get("value") {
                    match value {
                        Value::String(s) => result.push(s.clone()),
                        Value::Array(arr) => {
                            for item in arr {
                                if let Value::String(s) = item {
                                    result.push(s.clone());
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    result
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub name: String,
    pub downloads: Downloads,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Downloads {
    pub artifact: Artifact,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Metadata {
    pub versioning: Versioning,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Versioning {
    pub latest: String,
    pub release: String,
    pub versions: VersionList,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct VersionList {
    #[serde(rename = "version")]
    pub version_list: Vec<String>,
}

pub async fn get_loader_index(
    cache_file: &str,
    metadata_url: &str,
    group_versions: fn(Metadata) -> LoaderIndex,
) -> Result<LoaderIndex> {
    let json_path = launcher_path(None)?.join("manifest").join(cache_file);
    read_or_fetch_index(
        &json_path,
        || async {
            let metadata = download_xml::<Metadata>(metadata_url).await?;
            Ok(group_versions(metadata))
        },
        |index| Ok(serde_json::to_string_pretty(index)?),
    )
    .await
}

pub fn loader_manifest_path(prefix: &str, version: &str) -> Result<PathBuf> {
    ensure_safe_relative_path(version, "версии лоадера")?;
    Ok(launcher_path(None)?
        .join("manifest")
        .join(format!("{prefix}_{version}.json")))
}

pub async fn read_installer_manifest(prefix: &str, version: &str) -> Result<Option<Manifest>> {
    let path = loader_manifest_path(prefix, version)?;
    let content = match fs::read_to_string(&path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(LauncherError::DiskIo(format!(
                "Не удалось прочитать кэш манифеста {path:?}: {e:#}"
            ))
            .into())
        }
    };
    match serde_json::from_str::<Manifest>(&content) {
        Ok(manifest) => Ok(Some(manifest)),
        Err(e) => {
            log_err!("Манифест лоадера {path:?} повреждён ({e}), удаляю для переустановки");
            let _ = remove_file_if_exists(&path).await;
            Ok(None)
        }
    }
}

pub async fn modify_loader_manifest(
    prefix: &str,
    version: &str,
    maven_base: &str,
    manifest: &mut [VersionMod],
) -> Result<()> {
    let Some(version_manifest) = read_installer_manifest(prefix, version).await? else {
        return Ok(());
    };
    let main_class = version_manifest.main_class.clone();
    let target_id = format!("{}-{}", version_manifest.inherits_from.clone(), version);
    let library = loader_libraries(version_manifest.libraries, maven_base)?;

    if let Some(mod_item) = manifest.iter_mut().find(|m| m.id == target_id) {
        mod_item.main_class = main_class;
        mod_item.library = library;
    } else {
        return Err(LauncherError::LoaderSetup(format!(
            "В списке версий лоадера нет записи {target_id}, манифест {prefix}_{version} не применён"
        ))
        .into());
    }
    Ok(())
}

pub async fn apply_installed_manifest(
    state: &ProjectConfig,
    prefix: &str,
    maven_base: &str,
    manifest: &mut [VersionMod],
) -> Result<()> {
    if let Some(version) = state.loader_version.as_deref() {
        let manifest_path = loader_manifest_path(prefix, version)?;
        if manifest_path.exists() {
            modify_loader_manifest(prefix, version, maven_base, manifest).await?;
        }
    }
    Ok(())
}

pub fn loader_version_or_err(state: &ProjectConfig) -> Result<&str> {
    state
        .loader_version
        .as_deref()
        .ok_or(LauncherError::LoaderNotSelected.into())
}

pub(crate) fn find_loader_version<'a>(
    versions: &'a [VersionMod],
    target_id: &str,
) -> Result<&'a VersionMod> {
    versions
        .iter()
        .find(|v| v.id == target_id)
        .ok_or_else(|| LauncherError::LoaderSetup("Версия не найдена".to_string()).into())
}

pub fn current_loader_version(
    state: &ProjectConfig,
    versions: &[VersionMod],
) -> Result<VersionMod> {
    let version = loader_version_or_err(state)?;
    let target_id = format!("{}-{}", state.mc_version, version);

    Ok(find_loader_version(versions, &target_id)?.clone())
}

pub fn transform_loader_manifest(
    index: LoaderIndex,
    installer_url: impl Fn(&str, &str) -> String,
) -> Vec<VersionMod> {
    let mut manifest: Vec<VersionMod> = Vec::new();

    for (mc_version, loader_versions) in &index {
        for loader_version in loader_versions {
            let id = format!("{}-{}", mc_version, loader_version);
            let version_mod = VersionMod {
                url: installer_url(&id, loader_version),
                id,
                main_class: "".to_string(),
                library: Vec::new(),
            };

            manifest.push(version_mod);
        }
    }
    manifest
}

pub(crate) fn latest_version_matching(
    versions: &[VersionMod],
    prefix: Option<&str>,
) -> Option<String> {
    versions
        .iter()
        .filter_map(|v| match prefix {
            Some(prefix) => v.id.strip_prefix(prefix),
            None => Some(v.id.as_str()),
        })
        .max_by(|a, b| compare_versions(a, b))
        .map(str::to_string)
}

pub fn latest_list_version(
    versions: &[VersionMod],
    mc_version: &str,
    loader_name: &str,
) -> Result<String> {
    let prefix = format!("{}-", mc_version);
    latest_version_matching(versions, Some(&prefix)).ok_or_else(|| {
        LauncherError::LoaderSetup(format!("Нет версий {loader_name} для MC {mc_version}")).into()
    })
}

pub async fn read_or_fetch_index<T: DeserializeOwned>(
    json_path: &Path,
    rebuild: impl AsyncFnOnce() -> Result<T>,
    serialize: impl FnOnce(&T) -> Result<String>,
) -> Result<T> {
    if json_path.exists() {
        if let Ok(content) = fs::read_to_string(json_path).await {
            match serde_json::from_str::<T>(&content) {
                Ok(index) => return Ok(index),
                Err(e) => {
                    log_err!("Кэш {:?} повреждён ({}), перекачивание", json_path, e);
                }
            }
        }
        let _ = remove_file_if_exists(json_path).await;
    }

    let index = rebuild().await?;

    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).await.map_err(|e| {
            LauncherError::DiskIo(format!("Не удалось создать директорию {parent:?}: {e:#}"))
        })?;
    }
    let serialized = serialize(&index)?;
    write_atomic(json_path, serialized.as_bytes())
        .await
        .map_err(|e| {
            LauncherError::DiskIo(format!("Не удалось записать кэш {json_path:?}: {e:#}"))
        })?;

    Ok(index)
}

pub fn loader_libraries(libraries: Vec<Library>, maven_base: &str) -> Result<Vec<LibraryMod>> {
    let mut result = Vec::new();
    for lib in libraries {
        let name = lib.name;
        let artifact = lib.downloads.artifact;
        let url = if !artifact.url.is_empty() {
            artifact.url
        } else {
            maven_to_url(&name, maven_base)?
        };
        result.push(LibraryMod {
            name,
            path: artifact.path,
            url,
            hash: artifact.sha1,
            size: artifact.size,
        });
    }
    Ok(result)
}

pub async fn installer_artifacts_missing(base: &Path, libraries: &[Library]) -> Result<bool> {
    for lib in libraries {
        let artifact = &lib.downloads.artifact;
        if !artifact.url.is_empty() {
            continue;
        }
        let rel_path =
            resolve_library_rel_path(&lib.name, &artifact.path, "пути библиотеки лоадера")?;
        if !fs::try_exists(base.join("libraries").join(rel_path))
            .await
            .unwrap_or(false)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub type LoaderIndex = BTreeMap<String, Vec<String>>;

pub(crate) struct LoaderDef {
    pub name: &'static str,
    pub metadata_url: &'static str,
    pub cache_file: &'static str,
    pub maven_base: &'static str,
    pub manifest_prefix: &'static str,
    pub group_versions: fn(Metadata) -> LoaderIndex,
    pub installer_url: fn(&str, &str) -> String,
}

pub(crate) async fn loader_index(def: &LoaderDef) -> Result<LoaderIndex> {
    get_loader_index(def.cache_file, def.metadata_url, def.group_versions)
        .await
        .map_err(|e| {
            LauncherError::LoaderSetup(format!("Не удалось получить индекс {}: {e:#}", def.name))
                .into()
        })
}

pub(crate) async fn versions_with_installed(
    def: &LoaderDef,
    state: &ProjectConfig,
) -> Result<Vec<VersionMod>> {
    let mut manifest = transform_loader_manifest(loader_index(def).await?, def.installer_url);
    apply_installed_manifest(state, def.manifest_prefix, def.maven_base, &mut manifest)
        .await
        .map_err(|e| {
            LauncherError::LoaderSetup(format!(
                "Не удалось применить установленный манифест {}: {e:#}",
                def.name
            ))
        })?;
    Ok(manifest)
}

#[derive(Clone, Copy)]
pub(crate) struct InstallerLoader {
    pub def: &'static LoaderDef,
    pub client_jar: VanillaClientJar,
}

#[async_trait]
impl ModLoader for InstallerLoader {
    async fn versions(&self, state: &ProjectConfig) -> Result<Vec<VersionMod>> {
        versions_with_installed(self.def, state).await
    }

    async fn latest_version(
        &self,
        state: &ProjectConfig,
        versions: &[VersionMod],
    ) -> Result<String> {
        latest_list_version(versions, &state.mc_version, self.def.name)
    }

    async fn setup(&self, state: &ProjectConfig, manifest: &[VersionMod]) -> Result<()> {
        setup_loader(
            self.def.name,
            self.def.manifest_prefix,
            state,
            manifest,
            self.def.maven_base,
        )
        .await
    }

    async fn config(
        &self,
        state: &ProjectConfig,
        vanilla_config: GameConfig,
        version: &VersionMod,
    ) -> Result<GameConfig> {
        build_loader_config(
            self.def,
            state,
            vanilla_config,
            version,
            LoaderConfigOptions {
                vanilla_client_jar: self.client_jar,
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests;
