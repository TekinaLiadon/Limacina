use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::utils::errors::LauncherError;
use crate::{
    log_err,
    minecraft::{
        mod_loader::utils::resolve_library_rel_path,
        structs::LaunchConfig,
        vanilla::download::is_current_platform_library,
        vanilla::rules::is_rule_allowed,
        vanilla::structs::{ArgumentValue, Library, StringOrVec, VersionDetailsManifest},
    },
    state::dto::ProjectConfig,
    utils::{
        compare_versions,
        env_info::{get_launcher_name, launcher_path},
        get_classpath_separator,
    },
};

pub struct ArgumentsMap {
    pub map: HashMap<&'static str, String>,
}

impl ArgumentsMap {
    fn base() -> Self {
        let map = [
            ("${launcher_name}", get_launcher_name()),
            ("${launcher_version}", env!("CARGO_PKG_VERSION").to_string()),
            ("${user_type}", "mojang".to_string()),
            ("${clientid}", "1".to_string()),
            ("${auth_xuid}", "1".to_string()),
            (
                "${classpath_separator}",
                get_classpath_separator().to_string(),
            ),
        ]
        .into_iter()
        .collect();
        ArgumentsMap { map }
    }

    pub fn new(config: &LaunchConfig, assets_index: &str, version_type: &str) -> Self {
        let mut map = Self::base().with_paths(
            &config.mc_version,
            &config.game_dir,
            &config.assets_dir,
            &config.natives_dir,
            &config.libraries_dir,
        );
        map.map.extend([
            ("${auth_player_name}", config.username.clone()),
            ("${assets_index_name}", assets_index.to_string()),
            ("${auth_uuid}", config.uuid.clone()),
            ("${auth_access_token}", config.access_token.clone()),
            ("${version_type}", version_type.to_string()),
        ]);
        map
    }

    pub fn for_loader(state: &ProjectConfig) -> Result<Self> {
        let base_dir = launcher_path(Some(&state.project_name))
            .context("Не удалось определить путь к файлам проекта")?;
        let mut map = Self::base().with_paths(
            &state.mc_version,
            &base_dir,
            &base_dir.join("assets"),
            &base_dir.join("natives"),
            &base_dir.join("libraries"),
        );
        map.map.insert("${version_type}", "release".to_string());
        Ok(map)
    }

    fn with_paths(
        mut self,
        version_name: &str,
        game_dir: &Path,
        assets_dir: &Path,
        natives_dir: &Path,
        libraries_dir: &Path,
    ) -> Self {
        self.map.extend([
            ("${version_name}", version_name.to_string()),
            ("${game_directory}", game_dir.to_string_lossy().to_string()),
            ("${assets_root}", assets_dir.to_string_lossy().to_string()),
            (
                "${natives_directory}",
                natives_dir.to_string_lossy().to_string(),
            ),
            (
                "${library_directory}",
                libraries_dir.to_string_lossy().to_string(),
            ),
        ]);
        self
    }

    pub fn substitute_all(&self, args: Vec<String>) -> Vec<String> {
        args.into_iter()
            .map(|arg| self.get_value_by_key(&arg))
            .collect()
    }

    fn get_value_by_key(&self, arg: &str) -> String {
        let mut result = String::with_capacity(arg.len());
        let mut remaining = arg;
        while let Some(start) = remaining.find("${") {
            result.push_str(&remaining[..start]);
            let rest = &remaining[start..];
            match rest.find('}') {
                Some(end) => {
                    let placeholder = &rest[..=end];
                    match self.map.get(placeholder) {
                        Some(value) => result.push_str(value),
                        None => result.push_str(placeholder),
                    }
                    remaining = &rest[end + 1..];
                }
                None => {
                    result.push_str(rest);
                    return result;
                }
            }
        }
        result.push_str(remaining);
        result
    }
    fn get_value(&self, arg: &ArgumentValue) -> Vec<String> {
        match arg {
            ArgumentValue::Simple(s) => vec![self.get_value_by_key(s)],
            ArgumentValue::Conditional { value, rules } => {
                if is_rule_allowed(Some(rules)) {
                    match value {
                        StringOrVec::Single(s) => vec![self.get_value_by_key(s)],
                        StringOrVec::Multiple(vec) => {
                            vec.iter().map(|s| self.get_value_by_key(s)).collect()
                        }
                    }
                } else {
                    Vec::new()
                }
            }
        }
    }
}

pub async fn get_classpath(libraries: &[Library], config: &LaunchConfig) -> Result<Vec<String>> {
    let mut paths: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();

    for lib in libraries {
        if !is_current_platform_library(lib) {
            continue;
        }

        let (lib_path, rel_path, required) = if let Some(downloads) = &lib.downloads {
            if let Some(artifact) = &downloads.artifact {
                let rel_path = resolve_library_rel_path(
                    &lib.name,
                    &artifact.path,
                    "пути библиотеки в манифесте",
                )?;
                (
                    config.libraries_dir.join(&rel_path),
                    rel_path.to_string_lossy().to_string(),
                    !artifact.url.is_empty(),
                )
            } else {
                continue;
            }
        } else {
            let local_path = resolve_library_rel_path(&lib.name, "", "пути библиотеки в манифесте")
                .map_err(|e| {
                    LauncherError::ManifestParse(format!(
                        "Не удалось определить путь библиотеки: {e:#}"
                    ))
                })?;
            (
                config.libraries_dir.join(&local_path),
                local_path.to_string_lossy().to_string(),
                true,
            )
        };

        if tokio::fs::try_exists(&lib_path).await.unwrap_or(false) {
            paths.push(lib_path.to_string_lossy().to_string());
        } else if required {
            missing.push(rel_path);
        } else {
            log_err!(
                "Библиотека без ссылки для скачивания не найдена: {:?}",
                lib_path
            );
        }
    }

    if !missing.is_empty() {
        bail!(LauncherError::GameProcess(format!(
            "Библиотеки не найдены: {}. Запустите проверку целостности в настройках проекта",
            missing.join(", ")
        )));
    }

    Ok(paths)
}

pub fn get_jvm_args(
    manifest: &VersionDetailsManifest,
    config: &LaunchConfig,
    args_map: &ArgumentsMap,
) -> Vec<String> {
    let mut jvm_args = Vec::new();
    if let Some(arguments) = &manifest.arguments {
        jvm_args.extend(config.jvm_sub_arg.clone());
        for arg in &arguments.jvm {
            jvm_args.extend(args_map.get_value(arg));
        }
        let jvm_args = strip_classpath_args(jvm_args);
        return jvm_args;
    }

    jvm_args.extend(config.jvm_sub_arg.clone());
    jvm_args.push(format!(
        "-Djava.library.path={}",
        config.natives_dir.to_string_lossy()
    ));
    jvm_args
}

pub fn get_game_args(manifest: &VersionDetailsManifest, args_map: &ArgumentsMap) -> Vec<String> {
    let mut game_args = Vec::new();

    if let Some(arguments) = &manifest.arguments {
        for arg in &arguments.game {
            game_args.extend(args_map.get_value(arg));
        }
    }

    if let Some(mc_args) = &manifest.minecraft_arguments {
        for arg in mc_args.split_whitespace() {
            game_args.push(args_map.get_value_by_key(arg));
        }
    }
    game_args
}

pub fn filter_classpath(classpath: Vec<String>) -> Vec<String> {
    let mut latest_versions: HashMap<String, String> = HashMap::new();
    for path_str in &classpath {
        if let Some((coord, version)) = extract_maven_info(path_str) {
            if let Some(existing_version) = latest_versions.get(&coord) {
                if compare_versions(&version, existing_version) == Ordering::Greater {
                    latest_versions.insert(coord, version);
                }
            } else {
                latest_versions.insert(coord, version);
            }
        }
    }

    let mut final_classpath = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for path_str in classpath {
        let normalized = path_str.replace('\\', "/");
        if !seen.contains(&normalized) {
            if let Some((coord, version)) = extract_maven_info(&path_str) {
                if let Some(latest) = latest_versions.get(&coord) {
                    if &version == latest {
                        final_classpath.push(path_str.clone());
                        seen.insert(normalized);
                    }
                }
            } else {
                final_classpath.push(path_str.clone());
                seen.insert(normalized);
            }
        }
    }

    final_classpath
}

pub fn strip_classpath_args(args: Vec<String>) -> Vec<String> {
    let mut result = Vec::with_capacity(args.len());
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == "-cp" {
            skip_next = true;
            continue;
        }
        if arg.contains("${classpath}") {
            continue;
        }
        result.push(arg);
    }

    result
}

fn extract_maven_info(path_str: &str) -> Option<(String, String)> {
    let normalized = path_str.replace('\\', "/");
    let path = Path::new(&normalized);
    let file_name = path.file_name()?.to_str()?;
    let version_dir = path.parent()?;
    let version = version_dir.file_name()?.to_str()?;
    let artifact_dir = version_dir.parent()?;
    let artifact_id = artifact_dir.file_name()?.to_str()?;

    if !file_name.starts_with(artifact_id) || !file_name.contains(version) {
        return None;
    }

    let mut group_segments: Vec<&str> = Vec::new();
    let mut current = artifact_dir.parent()?;
    while let Some(segment) = current.file_name().and_then(|n| n.to_str()) {
        group_segments.push(segment);
        current = current.parent()?;
    }
    group_segments.reverse();

    Some((
        format!("{}:{}", group_segments.join("."), artifact_id),
        version.to_string(),
    ))
}

#[cfg(test)]
mod tests;
