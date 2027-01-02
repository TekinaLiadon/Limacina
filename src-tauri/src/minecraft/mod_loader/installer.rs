use anyhow::Result;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::{fs, process::Command, time::timeout};

use crate::utils::errors::LauncherError;
use crate::{
    log_err, log_info,
    minecraft::{
        mod_loader::{
            config::loader_version_jar_name,
            download::library_targets,
            manifest::{
                find_loader_version, installer_artifacts_missing, loader_libraries,
                loader_manifest_path, loader_version_or_err, read_installer_manifest, Manifest,
            },
        },
        structs::{LibraryMod, VersionMod},
    },
    state::dto::ProjectConfig,
    step_try,
    utils::{
        blocking,
        download_file::{download_file, write_atomic},
        env_info::{ensure_safe_relative_path, launcher_path, project_dir},
        fs_ops::{list_dir_entries, remove_dir_if_exists},
        integrity::{ensure_files, record_installed_hash, settle_install_step, IntegrityTarget},
        java::find_java,
        last_lines,
        step_events::StepHandle,
    },
};

#[cfg(target_os = "windows")]
use crate::minecraft::process::CREATE_NO_WINDOW;

const INSTALLER_TIMEOUT: Duration = Duration::from_secs(600);
const STDOUT_TAIL_LINES: usize = 20;

pub async fn create_installer_manifest(base_url: &Path) -> Result<()> {
    let launcher_profiles_path = base_url.join("launcher_profiles.json");
    if !tokio::fs::try_exists(&launcher_profiles_path)
        .await
        .unwrap_or(false)
    {
        let profiles = json!({
            "profiles": {},
            "selectedProfile": "",
            "clientToken": uuid::Uuid::new_v4().to_string(),
            "authenticationDatabase": {},
            "launcherVersion": {
                "name": "custom",
                "format": 21,
                "profilesFormat": 2
            }
        });

        let profiles_str = serde_json::to_string_pretty(&profiles).map_err(|e| {
            LauncherError::ManifestParse(format!("Не удалось сериализовать profiles: {e:#}"))
        })?;
        write_atomic(&launcher_profiles_path, profiles_str.as_bytes())
            .await
            .map_err(|e| {
                LauncherError::DiskIo(format!(
                    "Не удалось создать launcher_profiles.json: {launcher_profiles_path:?}: {e:#}"
                ))
            })?;
    }
    Ok(())
}

pub async fn run_loader_installer(
    loader_name: &str,
    installer_path: &Path,
    vanilla_dir: &Path,
    state_project: &ProjectConfig,
) -> Result<()> {
    let java_config = state_project.java_path.clone();
    let java_cmd = blocking(
        "Поиск Java для инсталлера лоадера",
        move || find_java(java_config),
    )
    .await??;
    let mut command = Command::new(java_cmd);
    command
        .arg("-jar")
        .arg(installer_path)
        .arg("--installClient")
        .arg(vanilla_dir)
        .kill_on_drop(true);

    #[cfg(target_os = "windows")]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let installer = timeout(INSTALLER_TIMEOUT, command.output());
    tokio::pin!(installer);
    let output = tokio::select! {
        result = &mut installer => result
            .map_err(|_| {
                LauncherError::LoaderSetup(format!(
                    "{loader_name} инсталлер не завершился за {} сек и был прерван",
                    INSTALLER_TIMEOUT.as_secs()
                ))
            })?
            .map_err(|e| {
                LauncherError::LoaderSetup(format!(
                    "Не удалось запустить {loader_name} инсталлер: {e:#}"
                ))
            })?,
        () = crate::state::launch_state::wait_until_cancelled(None) => {
            return Err(LauncherError::Cancelled.into());
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !stdout.is_empty() {
        log_info!("Stdout инсталлера {loader_name}: {}", stdout);
    }
    if !stderr.is_empty() {
        log_err!("Stderr инсталлера {loader_name}: {}", stderr);
    }

    if !output.status.success() {
        let details = if stderr.trim().is_empty() {
            last_lines(&stdout, STDOUT_TAIL_LINES)
        } else {
            stderr.into_owned()
        };
        return Err(LauncherError::LoaderSetup(format!(
            "{} инсталлер завершился с ошибкой (код {:?}):\n{}",
            loader_name,
            output.status.code(),
            details
        ))
        .into());
    }

    Ok(())
}

async fn version_subdirs(versions_dir: &Path) -> Result<Vec<PathBuf>> {
    let entries = list_dir_entries(versions_dir).await.map_err(|e| {
        LauncherError::DiskIo(format!("Не удалось прочитать {versions_dir:?}: {e:#}"))
    })?;
    let mut subdirs = Vec::new();
    for entry in entries {
        let path = entry.path();
        let is_dir = fs::metadata(&path)
            .await
            .map(|meta| meta.is_dir())
            .unwrap_or(false);
        if is_dir {
            subdirs.push(path);
        }
    }
    subdirs.sort();
    Ok(subdirs)
}

pub async fn move_version_jar(base_url: &Path, mc_version: &str) -> Result<()> {
    let versions_dir = base_url.join("versions");
    let jar_name = format!("{}.jar", mc_version);
    let target_jar = base_url.join(&jar_name);

    if tokio::fs::try_exists(&target_jar).await.unwrap_or(false) {
        return Ok(());
    }

    let direct = versions_dir.join(mc_version).join(&jar_name);
    if tokio::fs::try_exists(&direct).await.unwrap_or(false) {
        fs::rename(&direct, &target_jar).await.map_err(|e| {
            LauncherError::DiskIo(format!(
                "Не удалось переместить {direct:?} в {target_jar:?}: {e:#}"
            ))
        })?;
        return Ok(());
    }

    let mut inner_candidates: Vec<PathBuf> = Vec::new();
    for path in version_subdirs(&versions_dir).await? {
        let candidate = path.join(&jar_name);
        if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
            inner_candidates.push(candidate);
        }
    }
    inner_candidates.sort();

    let source = inner_candidates.first().cloned().ok_or_else(|| {
        LauncherError::LoaderSetup(format!(
            "Jar версии {mc_version} не найден в {versions_dir:?}"
        ))
    })?;

    fs::rename(&source, &target_jar).await.map_err(|e| {
        LauncherError::DiskIo(format!(
            "Не удалось переместить {source:?} в {target_jar:?}: {e:#}"
        ))
    })?;
    Ok(())
}

pub async fn find_manifest_json_in_dir(
    dir: &Path,
    mc_version: &str,
    loader_version: &str,
) -> Result<Option<PathBuf>> {
    let entries = list_dir_entries(dir)
        .await
        .map_err(|e| LauncherError::DiskIo(format!("Не удалось прочитать {dir:?}: {e:#}")))?;
    for entry in entries {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("json")
            && is_manifest_for_version(&p, mc_version, loader_version).await?
        {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

async fn is_manifest_for_version(
    path: &Path,
    mc_version: &str,
    loader_version: &str,
) -> Result<bool> {
    let content = match fs::read_to_string(path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(
                LauncherError::DiskIo(format!("Не удалось прочитать {path:?}: {e:#}")).into(),
            )
        }
    };
    let Ok(json) = serde_json::from_str::<Value>(&content) else {
        return Ok(false);
    };
    if json.get("inheritsFrom").and_then(|v| v.as_str()) != Some(mc_version) {
        return Ok(false);
    }
    let loader_suffix = format!("-{loader_version}");
    Ok(json
        .get("id")
        .and_then(|v| v.as_str())
        .is_some_and(|id| id.ends_with(&loader_suffix)))
}

pub async fn locate_installed_manifest(
    versions_dir: &Path,
    mc_version: &str,
    loader_version: &str,
) -> Result<PathBuf> {
    if let Some(json_path) =
        find_manifest_json_in_dir(versions_dir, mc_version, loader_version).await?
    {
        return Ok(json_path);
    }

    for path in version_subdirs(versions_dir).await? {
        if let Some(json_path) =
            find_manifest_json_in_dir(&path, mc_version, loader_version).await?
        {
            return Ok(json_path);
        }
    }

    Err(LauncherError::LoaderSetup(format!(
        "Манифест лоадера {loader_version} для игры {mc_version} не найден в {versions_dir:?}"
    ))
    .into())
}

pub fn manifest_paths(state_project: &ProjectConfig, prefix: &str) -> Result<(PathBuf, PathBuf)> {
    let version = loader_version_or_err(state_project)?;
    let manifest_path = loader_manifest_path(prefix, version)?;
    let project_dir = launcher_path(Some(&state_project.project_name))?;
    Ok((manifest_path, project_dir))
}

pub async fn start_installer(
    loader_name: &str,
    manifest_prefix: &str,
    installer_path: &Path,
    vanilla_dir: &Path,
    state_project: &ProjectConfig,
) -> Result<Manifest> {
    ensure_safe_relative_path(&state_project.mc_version, "версии игры")?;
    run_loader_installer(loader_name, installer_path, vanilla_dir, state_project).await?;

    let (loader_manifest, base_url) = manifest_paths(state_project, manifest_prefix)?;
    let versions_dir = base_url.join("versions");
    let loader_version = loader_version_or_err(state_project)?;

    let source =
        locate_installed_manifest(&versions_dir, &state_project.mc_version, loader_version).await?;

    move_version_jar(&base_url, &state_project.mc_version).await?;

    if source != loader_manifest {
        if let Some(parent) = loader_manifest.parent() {
            fs::create_dir_all(parent).await.map_err(|e| {
                LauncherError::DiskIo(format!("Не удалось создать {parent:?}: {e:#}"))
            })?;
        }
        fs::rename(&source, &loader_manifest).await.map_err(|e| {
            LauncherError::DiskIo(format!(
                "Не удалось переместить {source:?} в {loader_manifest:?}: {e:#}"
            ))
        })?;
    }

    if let Err(e) = remove_dir_if_exists(&versions_dir).await {
        log_err!(
            "Не удалось очистить каталог версий {:?} после установки лоадера {}: {}",
            versions_dir,
            loader_name,
            e
        );
    }

    let version_manifest = read_installer_manifest(manifest_prefix, loader_version)
        .await?
        .ok_or_else(|| {
            LauncherError::LoaderSetup(format!(
                "Инсталлер {loader_name} записал некорректный манифест, файл удалён — повторите установку"
            ))
        })?;
    Ok(version_manifest)
}

pub(crate) async fn install_loader_files(
    step: StepHandle,
    base: &Path,
    project: &str,
    version_id: &str,
    library: &[LibraryMod],
    installer_url: &str,
) -> Result<()> {
    let mut targets = library_targets(library)?;
    targets.push(IntegrityTarget::sha1_url(
        PathBuf::from(loader_version_jar_name(version_id)),
        "",
        installer_url.to_string(),
    ));
    let report = step_try!(step, ensure_files(&step, base, project, targets).await);
    step_try!(
        step,
        record_installed_hash(
            project,
            base,
            &PathBuf::from(loader_version_jar_name(version_id)),
        )
        .await
    );
    settle_install_step(step, &report)
}

pub(crate) async fn install_version_files(
    state: &ProjectConfig,
    version_info: &VersionMod,
    library: &[LibraryMod],
    label: String,
) -> Result<()> {
    let step = StepHandle::start("loader", label);
    let base = step_try!(
        step,
        project_dir(&state.project_name, LauncherError::LoaderSetup)
    );
    install_loader_files(
        step,
        &base,
        &state.project_name,
        &version_info.id,
        library,
        &version_info.url,
    )
    .await
}

pub async fn setup_loader(
    loader_name: &str,
    manifest_prefix: &str,
    state: &ProjectConfig,
    manifest: &[VersionMod],
    maven_base: &str,
) -> Result<()> {
    let base_url = launcher_path(Some(&state.project_name))?;
    let loader_version = loader_version_or_err(state)?;
    let target_version = format!("{}-{}", state.mc_version, loader_version);
    let version_info = find_loader_version(manifest, &target_version)?;
    let label = format!("Установка {loader_name}");

    if let Some(version_manifest) = read_installer_manifest(manifest_prefix, loader_version).await?
    {
        if !installer_artifacts_missing(&base_url, &version_manifest.libraries).await? {
            let library = loader_libraries(version_manifest.libraries, maven_base)?;
            install_version_files(state, version_info, &library, label.clone()).await?;
            log_info!("{} уже установлен, проверка файлов завершена", loader_name);
            return Ok(());
        }
        log_info!(
            "{} требует повторной установки: отсутствуют локальные артефакты",
            loader_name
        );
    }

    let step = StepHandle::start("loader", label);

    step.detail("Скачивание инсталлера");
    step.set_total(1);
    let installer_path = base_url.join(loader_version_jar_name(&target_version));
    step_try!(
        step,
        download_file(&version_info.url, &installer_path).await
    );
    step.inc();

    step_try!(step, create_installer_manifest(&base_url).await);

    step.detail("Запуск инсталлера");
    log_info!("Запуск инсталлера {}", loader_name);
    let loader_manifest = step_try!(
        step,
        start_installer(
            loader_name,
            manifest_prefix,
            &installer_path,
            &base_url,
            state
        )
        .await
    );
    let library = step_try!(
        step,
        loader_libraries(loader_manifest.libraries, maven_base)
    );

    step.detail("Скачивание библиотек");
    log_info!("Скачивание библиотек {}", loader_name);
    install_loader_files(
        step,
        &base_url,
        &state.project_name,
        &target_version,
        &library,
        &version_info.url,
    )
    .await?;

    log_info!("Установка {} завершена", loader_name);
    Ok(())
}

#[cfg(test)]
mod tests;
