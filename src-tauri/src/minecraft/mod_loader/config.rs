use std::path::Path;

use crate::utils::errors::LauncherError;
use crate::{
    log_info,
    minecraft::{
        mod_loader::{
            manifest::{
                loader_libraries, loader_version_or_err, read_installer_manifest, LoaderDef,
                Manifest,
            },
            utils::library_rel_path,
        },
        structs::{GameConfig, LibraryMod, VersionMod},
        vanilla::config::{filter_classpath, strip_classpath_args, ArgumentsMap},
    },
    state::dto::ProjectConfig,
    utils::env_info::project_dir,
};
use anyhow::Result;

#[derive(Clone, Copy)]
pub(crate) enum VanillaClientJar {
    Keep,
    Drop,
}

pub(crate) struct LoaderConfigOptions {
    pub vanilla_client_jar: VanillaClientJar,
}

pub(crate) async fn build_loader_config(
    def: &LoaderDef,
    state: &ProjectConfig,
    vanilla_config: GameConfig,
    version: &VersionMod,
    options: LoaderConfigOptions,
) -> Result<GameConfig> {
    log_info!("Сборка classpath {}", def.name);
    let target_version = loader_version_or_err(state)?;
    let mut manifest = match read_installer_manifest(def.manifest_prefix, target_version).await? {
        Some(manifest) => manifest,
        None => {
            return Err(LauncherError::LoaderSetup(format!(
                "Манифест {} для версии {target_version} не найден, запустите установку игры, чтобы скачать файлы лоадера",
                def.name
            ))
            .into())
        }
    };

    let libraries = if version.library.is_empty() {
        let manifest_libraries = std::mem::take(&mut manifest.libraries);
        loader_libraries(manifest_libraries, def.maven_base)
    } else {
        Ok(version.library.clone())
    }
    .map_err(|e| {
        LauncherError::LoaderSetup(format!("Не удалось собрать библиотеки {}: {e:#}", def.name))
    })?;
    let classpath = merge_loader_classpath(
        state,
        &vanilla_config.classpath,
        version,
        &libraries,
        options.vanilla_client_jar,
    )
    .await
    .map_err(|e| {
        LauncherError::LoaderSetup(format!("Не удалось собрать classpath {}: {e:#}", def.name))
    })?;
    let clean_classpath = filter_classpath(classpath);

    let args_map = loader_args_map(state)?;
    let game_args = merge_game_args(
        vanilla_config.game_args.clone(),
        loader_game_args(&args_map, &manifest),
    );
    let jvm_args = [
        &vanilla_config.jvm_args[..],
        &loader_jvm_args(&args_map, &manifest)[..],
    ]
    .concat();
    let main_class = require_main_class(def.name, &manifest.main_class)?;

    Ok(vanilla_config
        .with_args(jvm_args, game_args)
        .with_loader(clean_classpath, main_class))
}

pub(crate) fn require_main_class(loader_name: &str, main_class: &str) -> Result<String> {
    if main_class.is_empty() {
        return Err(LauncherError::LoaderSetup(format!(
            "Манифест {loader_name} не содержит mainClass"
        ))
        .into());
    }
    Ok(main_class.to_string())
}

async fn merge_loader_classpath(
    state: &ProjectConfig,
    vanilla_classpath: &[String],
    version: &VersionMod,
    libraries: &[LibraryMod],
    vanilla_client_jar: VanillaClientJar,
) -> Result<Vec<String>> {
    match vanilla_client_jar {
        VanillaClientJar::Keep => {
            merge_classpath(
                &state.project_name,
                &version.id,
                libraries,
                vanilla_classpath,
            )
            .await
        }
        VanillaClientJar::Drop => {
            let mut classpath =
                merge_classpath(&state.project_name, &version.id, libraries, &[]).await?;
            let client_jar = project_dir(&state.project_name, LauncherError::LoaderSetup)?
                .join(format!("{}.jar", state.mc_version));
            for entry in vanilla_classpath {
                if is_vanilla_client_jar(entry, &client_jar).await {
                    continue;
                }
                classpath.push(entry.clone());
            }
            Ok(classpath)
        }
    }
}

async fn is_vanilla_client_jar(entry: &str, client_jar: &Path) -> bool {
    match (
        tokio::fs::canonicalize(entry).await,
        tokio::fs::canonicalize(client_jar).await,
    ) {
        (Ok(entry_path), Ok(client_path)) => entry_path == client_path,
        _ => entry.replace('\\', "/") == client_jar.to_string_lossy().replace('\\', "/"),
    }
}

pub fn loader_version_jar_name(version_id: &str) -> String {
    format!("{}.jar", version_id)
}

pub fn loader_args_map(state: &ProjectConfig) -> Result<ArgumentsMap> {
    Ok(
        ArgumentsMap::for_loader(state)
            .map_err(|e| LauncherError::LoaderSetup(format!("{e:#}")))?,
    )
}

pub fn loader_jvm_args(args_map: &ArgumentsMap, manifest: &Manifest) -> Vec<String> {
    strip_classpath_args(args_map.substitute_all(manifest.arguments.jvm_strings()))
}

pub fn loader_game_args(args_map: &ArgumentsMap, manifest: &Manifest) -> Vec<String> {
    let mut args = args_map.substitute_all(manifest.arguments.game_strings());
    if let Some(mc_args) = &manifest.minecraft_arguments {
        args.extend(
            args_map.substitute_all(mc_args.split_whitespace().map(str::to_string).collect()),
        );
    }
    args
}

pub fn merge_game_args(mut game_args: Vec<String>, loader_game: Vec<String>) -> Vec<String> {
    let mut i = 0;
    while i < loader_game.len() {
        let arg = &loader_game[i];
        if arg.starts_with("--") {
            let flag = arg.clone();
            let Some(value) = loader_game.get(i + 1).cloned() else {
                i += 1;
                continue;
            };
            if value.starts_with("${") {
                i += 1;
                continue;
            }
            if !game_args.iter().any(|a| a == &flag) {
                game_args.push(flag);
                game_args.push(value);
                i += 1;
            }
        }
        i += 1;
    }
    game_args
}

pub async fn merge_classpath(
    project_name: &str,
    version_id: &str,
    libraries: &[LibraryMod],
    vanilla_classpath: &[String],
) -> Result<Vec<String>> {
    let base_path = project_dir(project_name, LauncherError::LoaderSetup)?;
    let version_jar = base_path.join(loader_version_jar_name(version_id));
    let libraries_path = base_path.join("libraries");

    let mut classpath = build_mod_classpath(libraries, &libraries_path)
        .await
        .map_err(|e| {
            LauncherError::LoaderSetup(format!("Не удалось собрать classpath модов: {e:#}"))
        })?;
    classpath.push(version_jar.to_string_lossy().to_string());

    let mut result_classpath = vanilla_classpath.to_vec();
    result_classpath.extend(classpath);
    Ok(result_classpath)
}

async fn build_mod_classpath(
    libraries: &[LibraryMod],
    libraries_dir: &Path,
) -> Result<Vec<String>> {
    let mut paths: Vec<String> = Vec::new();

    for lib in libraries {
        let lib_path = libraries_dir.join(library_rel_path(lib)?);

        if tokio::fs::try_exists(&lib_path).await.unwrap_or(false) {
            paths.push(lib_path.to_string_lossy().to_string());
        } else {
            return Err(
                LauncherError::LoaderSetup(format!("Библиотека не найдена: {lib_path:?}")).into(),
            );
        }
    }

    Ok(paths)
}

#[cfg(test)]
mod tests;
