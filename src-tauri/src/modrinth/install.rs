mod apply;
mod cleanup;
mod manifest;
mod resolve;

pub use apply::{install_project, InstallContext};
#[allow(unused_imports)]
pub use apply::{InstallReport, ModCleanupReport};
#[allow(unused_imports)]
pub use cleanup::UpdateCheck;
pub use cleanup::{check_updates, cleanup_mods_outside_set, uninstall_project};
#[cfg(test)]
#[allow(unused_imports)]
pub use manifest::sync_installed_from_hashes;
#[allow(unused_imports)]
pub use manifest::{load_manifest, save_manifest};
pub use manifest::{sync_installed_from_scan, sync_installed_from_scan_full};
#[allow(unused_imports)]
pub use resolve::pick_version;

#[cfg(test)]
mod test_support {
    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;

    use crate::modrinth::structs::{ManifestEntry, ModrinthManifest, ModrinthVersion};
    use crate::test_support::MockEnv;
    use mockito::{Mock, ServerGuard};

    pub(super) use crate::modrinth::client::clear_response_cache_for_tests;
    pub(super) use crate::test_support::{part_files_in, sha1_hex, LauncherDirGuard};
    pub(super) use mockito::Matcher;
    pub(super) use serde_json::json;

    use super::{check_updates, install_project, load_manifest, save_manifest, InstallContext};

    pub(super) struct ModrinthEnv {
        pub(super) dir: LauncherDirGuard,
        pub(super) server: ServerGuard,
    }

    impl ModrinthEnv {
        pub(super) async fn acquire(label: &str) -> Self {
            let MockEnv { dir, server } = MockEnv::acquire_v2(label).await;
            Self { dir, server }
        }

        pub(super) fn project_dir(&self) -> PathBuf {
            self.dir.project_dir("Test")
        }

        pub(super) fn install_ctx(&self) -> InstallContext {
            let project_dir = self.project_dir();
            InstallContext {
                loaders: vec!["fabric".to_string()],
                game_versions: vec!["1.21.1".to_string()],
                mods_dir: project_dir.join("mods"),
                manifest_path: project_dir.join("modrinth.json"),
            }
        }
    }

    pub(super) fn version_json(
        id: &str,
        project_id: &str,
        version_number: &str,
        url: String,
        sha1: String,
        size: u64,
        deps: serde_json::Value,
    ) -> serde_json::Value {
        json!({
            "id": id,
            "project_id": project_id,
            "name": format!("Mod {}", project_id),
            "version_number": version_number,
            "dependencies": deps,
            "game_versions": ["1.21.1"],
            "loaders": ["fabric"],
            "version_type": "release",
            "files": [{
                "hashes": {"sha1": sha1},
                "url": url,
                "filename": format!("{}.jar", project_id),
                "primary": true,
                "size": size,
                "file_type": null
            }]
        })
    }

    pub(super) fn project_json(id: &str, title: &str) -> serde_json::Value {
        json!({"id": id, "project_type": "mod", "title": title})
    }

    pub(super) async fn mock_version_list(env: &mut ModrinthEnv, version: serde_json::Value) {
        mock_project_versions(env, "A", &[version]).await;
        mock_projects_list(env, &[("A", "Mod A")]).await;
    }

    pub(super) async fn mock_project_versions(
        env: &mut ModrinthEnv,
        project_id: &str,
        versions: &[serde_json::Value],
    ) -> Mock {
        env.server
            .mock("GET", format!("/v2/project/{project_id}/version").as_str())
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(json!(versions).to_string())
            .create_async()
            .await
    }

    pub(super) async fn mock_projects_list(
        env: &mut ModrinthEnv,
        projects: &[(&str, &str)],
    ) -> Mock {
        env.server
            .mock("GET", "/v2/projects")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(
                json!(projects
                    .iter()
                    .map(|(id, title)| project_json(id, title))
                    .collect::<Vec<_>>())
                .to_string(),
            )
            .expect(1)
            .create_async()
            .await
    }

    pub(super) async fn mock_single_version(
        env: &mut ModrinthEnv,
        version_id: &str,
        version: &serde_json::Value,
    ) -> Mock {
        env.server
            .mock("GET", format!("/v2/version/{version_id}").as_str())
            .with_status(200)
            .with_body(version.to_string())
            .create_async()
            .await
    }

    pub(super) async fn mock_cdn_jar(env: &mut ModrinthEnv, path: &str, body: &[u8]) -> Mock {
        env.server
            .mock("GET", path)
            .with_status(200)
            .with_body(body)
            .create_async()
            .await
    }

    pub(super) async fn mock_pinned_dependency_env(
        env: &mut ModrinthEnv,
        version_a: serde_json::Value,
        pinned_id: &str,
        pinned_version: &serde_json::Value,
        jar_b2: &[u8],
        jar_a: &[u8],
    ) {
        let version_b2 = named_b_jar_version(env, "verB2", "2.0.0", jar_b2);
        mock_project_versions(env, "A", &[version_a]).await;
        mock_single_version(env, pinned_id, pinned_version).await;
        mock_project_versions(env, "B", &[version_b2]).await;
        mock_projects_list(env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        mock_cdn_jar(env, "/cdn/a.jar", jar_a).await;
        mock_cdn_jar(env, "/cdn/b-2.0.0.jar", jar_b2).await;
    }

    pub(super) struct DependencyChainMocks {
        pub(super) versions_a: Mock,
        pub(super) versions_b: Mock,
        pub(super) projects: Mock,
        pub(super) jar_a: Mock,
        pub(super) jar_b: Mock,
    }

    pub(super) async fn mock_dependency_chain(
        env: &mut ModrinthEnv,
        jar_a: &[u8],
        jar_b: &[u8],
    ) -> DependencyChainMocks {
        let version_a = a_version(env, jar_a, required_dep("B", None));
        let version_b = jar_version(env, "verB", "B", "0.2.0", "b.jar", jar_b, json!([]));
        let versions_a = mock_project_versions(env, "A", &[version_a]).await;
        let versions_b = mock_project_versions(env, "B", &[version_b]).await;
        let projects = mock_projects_list(env, &[("A", "Mod A"), ("B", "Mod B")]).await;
        let jar_a = mock_cdn_jar(env, "/cdn/a.jar", jar_a).await;
        let jar_b = mock_cdn_jar(env, "/cdn/b.jar", jar_b).await;
        DependencyChainMocks {
            versions_a,
            versions_b,
            projects,
            jar_a,
            jar_b,
        }
    }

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

    pub(super) fn jar_version(
        env: &ModrinthEnv,
        id: &str,
        project_id: &str,
        version_number: &str,
        jar_name: &str,
        jar: &[u8],
        deps: serde_json::Value,
    ) -> serde_json::Value {
        version_json(
            id,
            project_id,
            version_number,
            format!("{}/cdn/{jar_name}", env.server.url()),
            sha1_hex(jar),
            jar.len() as u64,
            deps,
        )
    }

    pub(super) fn with_filename(version: serde_json::Value, filename: &str) -> serde_json::Value {
        let mut version = version;
        version["files"][0]["filename"] = json!(filename);
        version
    }

    pub(super) fn required_dep(project_id: &str, version_id: Option<&str>) -> serde_json::Value {
        json!([{
            "version_id": version_id,
            "project_id": project_id,
            "file_name": null,
            "dependency_type": "required"
        }])
    }

    pub(super) fn a_version(
        env: &ModrinthEnv,
        jar_a: &[u8],
        deps: serde_json::Value,
    ) -> serde_json::Value {
        jar_version(env, "verA", "A", "1.0.0", "a.jar", jar_a, deps)
    }

    pub(super) fn named_b_jar_version(
        env: &ModrinthEnv,
        id: &str,
        version_number: &str,
        jar: &[u8],
    ) -> serde_json::Value {
        with_filename(
            jar_version(
                env,
                id,
                "B",
                version_number,
                &format!("b-{version_number}.jar"),
                jar,
                json!([]),
            ),
            &format!("B-{version_number}.jar"),
        )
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

    pub(super) fn version_jar_path(env: &ModrinthEnv, version: &serde_json::Value) -> String {
        let url = version["files"][0]["url"].as_str().unwrap().to_string();
        url.strip_prefix(env.server.url().as_str())
            .unwrap()
            .to_string()
    }

    pub(super) async fn mock_install_env(
        env: &mut ModrinthEnv,
        version: serde_json::Value,
        jar_body: &[u8],
        cdn_expect: usize,
    ) {
        let path = version_jar_path(env, &version);
        mock_version_list(env, version).await;
        env.server
            .mock("GET", path.as_str())
            .with_status(200)
            .with_body(jar_body)
            .expect(cdn_expect)
            .create_async()
            .await;
    }

    pub(super) fn parsed_version(value: serde_json::Value) -> ModrinthVersion {
        serde_json::from_value(value).unwrap()
    }

    pub(super) async fn mock_version_env(
        env: &mut ModrinthEnv,
        version: serde_json::Value,
        jar: &[u8],
    ) {
        mock_install_env(env, version, jar, 1).await;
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

    pub(super) async fn updates_by_project(
        ctx: &InstallContext,
    ) -> HashMap<String, Option<String>> {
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

    pub(super) async fn mock_pinned_version(
        env: &mut ModrinthEnv,
        version: serde_json::Value,
        jar: &[u8],
    ) {
        let version_id = version["id"].as_str().unwrap().to_string();
        mock_single_version(env, &version_id, &version).await;
        let path = version_jar_path(env, &version);
        env.server
            .mock("GET", path.as_str())
            .with_status(200)
            .with_body(jar)
            .create_async()
            .await;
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

    pub(super) fn manifest_entry(
        project: &str,
        sha1: &str,
        version_id: &str,
        version_number: &str,
    ) -> ManifestEntry {
        ManifestEntry {
            project_id: project.to_string(),
            slug: None,
            title: format!("Mod {project}"),
            icon_url: None,
            filename: format!("{project}.jar"),
            sha1: sha1.to_string(),
            version_id: version_id.to_string(),
            version_number: version_number.to_string(),
        }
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

    pub(super) async fn mock_foreign_version_files(
        env: &mut ModrinthEnv,
        lookup: serde_json::Value,
        expected_hits: usize,
    ) -> Mock {
        env.server
            .mock("POST", "/v2/version_files")
            .with_status(200)
            .with_body(lookup.to_string())
            .expect(expected_hits)
            .create_async()
            .await
    }

    pub(super) async fn seed_mod_manifest(
        ctx: &InstallContext,
        entries: Vec<(&str, ManifestEntry)>,
    ) {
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
}
