use std::collections::{HashMap, HashSet};

use crate::modrinth::structs::{ManifestEntry, ModrinthManifest};

pub(super) use crate::modrinth::client::clear_response_cache_for_tests;
pub(super) use crate::modrinth::test_support::{
    a_version, jar_version, manifest_entry, mock_cdn_jar, mock_dependency_chain,
    mock_foreign_version_files, mock_install_env, mock_pinned_dependency_env, mock_pinned_version,
    mock_project_versions, mock_projects_list, mock_single_version, mock_version_env,
    mock_version_list, named_b_jar_version, parsed_version, project_json, required_dep,
    version_json, with_filename, ModrinthEnv,
};
pub(super) use crate::test_support::{part_files_in, sha1_hex, LauncherDirGuard};
pub(super) use mockito::Matcher;
pub(super) use serde_json::json;

use super::{check_updates, install_project, load_manifest, save_manifest, InstallContext};

pub(super) async fn install_first_version(
    env: &mut ModrinthEnv,
    version: serde_json::Value,
    jar: &[u8],
) -> InstallContext {
    mock_version_env(env, version, jar).await;
    let ctx = env.install_ctx();
    install_project(&ctx, "A", None)
        .await
        .expect("первая установка мода");
    ctx
}

pub(super) fn incompatible_b_version(env: &ModrinthEnv, jar: &[u8]) -> serde_json::Value {
    let mut version = version_json(
        "verBOld",
        "B",
        "0.9.0",
        format!("{}/cdn/b-0.9.0.jar", env.server.url()),
        sha1_hex(jar),
        jar.len() as u64,
        json!([]),
    );
    version["game_versions"] = json!(["1.20.1"]);
    version["files"][0]["filename"] = json!("B-0.9.0.jar");
    version
}

pub(super) async fn seed_installed_dependency(
    env: &ModrinthEnv,
    filename: &str,
    version_id: &str,
    version_number: &str,
    jar: &[u8],
) -> InstallContext {
    let ctx = env.install_ctx();
    let mut entry_b = manifest_entry("B", &sha1_hex(jar), version_id, version_number);
    entry_b.filename = filename.to_string();
    seed_mod_manifest(&ctx, vec![("B", entry_b)]).await;
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
    tokio::fs::write(ctx.mods_dir.join(filename), jar)
        .await
        .unwrap();
    ctx
}

pub(super) async fn updates_by_project(ctx: &InstallContext) -> HashMap<String, Option<String>> {
    let updates = check_updates(ctx).await.expect("проверка обновлений");
    updates
        .into_iter()
        .map(|update| (update.project_id, update.available_version))
        .collect()
}

pub(super) fn named_jar_version(
    env: &ModrinthEnv,
    id: &str,
    version_number: &str,
    jar: &[u8],
) -> serde_json::Value {
    with_filename(
        jar_version(
            env,
            id,
            "A",
            version_number,
            &format!("a-{version_number}.jar"),
            jar,
            json!([]),
        ),
        &format!("A-{version_number}.jar"),
    )
}

pub(super) async fn setup_installed_version_update(
    env: &mut ModrinthEnv,
    v2_filename: Option<&str>,
) -> (InstallContext, Vec<u8>, Vec<u8>) {
    let jar_v1 = b"mod a v1".to_vec();
    let jar_v2 = b"mod a v2".to_vec();
    let version_v1 = jar_version(env, "ver1", "A", "1.0.0", "a-1.0.0.jar", &jar_v1, json!([]));
    let version_v2 = jar_version(env, "ver2", "A", "2.0.0", "a-2.0.0.jar", &jar_v2, json!([]));
    let version_v2 = match v2_filename {
        Some(name) => with_filename(version_v2, name),
        None => version_v2,
    };

    let ctx = install_first_version(env, version_v1, &jar_v1).await;

    clear_response_cache_for_tests();
    mock_version_env(env, version_v2, &jar_v2).await;
    (ctx, jar_v1, jar_v2)
}

pub(super) fn mods_dir_file_names(ctx: &InstallContext) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&ctx.mods_dir)
        .expect("чтение каталога mods")
        .map(|entry| {
            entry
                .expect("запись каталога mods")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    names.sort();
    names
}

pub(super) async fn manifest_entry_of(ctx: &InstallContext, project: &str) -> ManifestEntry {
    load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста")
        .mods
        .get(project)
        .expect("запись мода в манифесте")
        .clone()
}

pub(super) async fn seed_mod_manifest(ctx: &InstallContext, entries: Vec<(&str, ManifestEntry)>) {
    if let Some(parent) = ctx.manifest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .expect("создание каталога проекта");
    }
    let manifest = ModrinthManifest {
        mods: entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        known_hashes: Vec::new(),
    };
    save_manifest(&ctx.manifest_path, &manifest)
        .await
        .expect("запись стартового манифеста");
}

pub(super) async fn seeded_env(
    label: &str,
    entries: Vec<(&str, ManifestEntry)>,
) -> (ModrinthEnv, InstallContext) {
    let env = ModrinthEnv::acquire(label).await;
    let ctx = env.install_ctx();
    seed_mod_manifest(&ctx, entries).await;
    (env, ctx)
}

pub(super) async fn assert_manifest_keys(ctx: &InstallContext, removed: &str, kept: &str) {
    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(!manifest.mods.contains_key(removed));
    assert!(manifest.mods.contains_key(kept));
}

pub(super) async fn seed_cleanup_env(
    label: &str,
    keep: &str,
    extra: &[(&str, &str)],
) -> (ModrinthEnv, InstallContext) {
    let (env, ctx) = seeded_env(
        label,
        vec![(keep, manifest_entry(keep, "hash-keep", "verKeep", "1.0.0"))],
    )
    .await;
    let mods_dir = ctx.mods_dir.clone();
    tokio::fs::create_dir_all(&mods_dir)
        .await
        .expect("создание папки модов");
    tokio::fs::write(mods_dir.join(format!("{keep}.jar")), b"kept mod")
        .await
        .expect("запись мода из набора");
    for (filename, content) in extra {
        tokio::fs::write(mods_dir.join(filename), content.as_bytes())
            .await
            .expect("запись файла в папку модов");
    }
    (env, ctx)
}

pub(super) fn keep_set(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| (*id).to_string()).collect()
}

#[cfg(unix)]
pub(super) fn set_dir_permissions(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = std::fs::metadata(path)
        .expect("метаданные каталога проекта")
        .permissions();
    permissions.set_mode(mode);
    std::fs::set_permissions(path, permissions).expect("права каталога проекта");
}
