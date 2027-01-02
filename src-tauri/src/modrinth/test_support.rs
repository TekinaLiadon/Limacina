use std::path::PathBuf;

use crate::modrinth::install::InstallContext;
use crate::modrinth::modset::ModsetRecord;
use crate::modrinth::structs::{ManifestEntry, ModrinthVersion};
use crate::test_support::{sha1_hex, LauncherDirGuard, MockEnv};
use mockito::{Matcher, Mock, ServerGuard};
use serde_json::json;

pub(crate) struct ModrinthEnv {
    pub(crate) dir: LauncherDirGuard,
    pub(crate) server: ServerGuard,
}

impl ModrinthEnv {
    pub(crate) async fn acquire(label: &str) -> Self {
        let MockEnv { dir, server } = MockEnv::acquire_v2(label).await;
        Self { dir, server }
    }

    pub(crate) fn project_dir(&self) -> PathBuf {
        self.dir.project_dir("Test")
    }

    pub(crate) fn install_ctx(&self) -> InstallContext {
        let project_dir = self.project_dir();
        InstallContext {
            loaders: vec!["fabric".to_string()],
            game_versions: vec!["1.21.1".to_string()],
            mods_dir: project_dir.join("mods"),
            manifest_path: project_dir.join("modrinth.json"),
        }
    }
}

pub(crate) fn record(
    source: &str,
    project_id: Option<&str>,
    slug: Option<&str>,
    version_id: Option<&str>,
) -> ModsetRecord {
    ModsetRecord {
        source: source.to_string(),
        project_id: project_id.map(str::to_string),
        slug: slug.map(str::to_string),
        version_id: version_id.map(str::to_string),
        version_number: Some("1.0.0".to_string()),
        title: Some("Test Mod".to_string()),
        filename: Some("test-mod.jar".to_string()),
    }
}

pub(crate) fn version_json(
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

pub(crate) fn project_json(id: &str, title: &str) -> serde_json::Value {
    json!({"id": id, "project_type": "mod", "title": title})
}

pub(crate) async fn mock_version_list(env: &mut ModrinthEnv, version: serde_json::Value) {
    mock_project_versions(env, "A", &[version]).await;
    mock_projects_list(env, &[("A", "Mod A")]).await;
}

pub(crate) async fn mock_project_versions(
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

pub(crate) async fn mock_projects_list(env: &mut ModrinthEnv, projects: &[(&str, &str)]) -> Mock {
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

pub(crate) async fn mock_single_version(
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

pub(crate) async fn mock_cdn_jar(env: &mut ModrinthEnv, path: &str, body: &[u8]) -> Mock {
    env.server
        .mock("GET", path)
        .with_status(200)
        .with_body(body)
        .create_async()
        .await
}

pub(crate) async fn mock_pinned_dependency_env(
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

pub(crate) struct DependencyChainMocks {
    pub(crate) versions_a: Mock,
    pub(crate) versions_b: Mock,
    pub(crate) projects: Mock,
    pub(crate) jar_a: Mock,
    pub(crate) jar_b: Mock,
}

pub(crate) async fn mock_dependency_chain(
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

pub(crate) fn jar_version(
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

pub(crate) fn with_filename(version: serde_json::Value, filename: &str) -> serde_json::Value {
    let mut version = version;
    version["files"][0]["filename"] = json!(filename);
    version
}

pub(crate) fn required_dep(project_id: &str, version_id: Option<&str>) -> serde_json::Value {
    json!([{
        "version_id": version_id,
        "project_id": project_id,
        "file_name": null,
        "dependency_type": "required"
    }])
}

pub(crate) fn a_version(
    env: &ModrinthEnv,
    jar_a: &[u8],
    deps: serde_json::Value,
) -> serde_json::Value {
    jar_version(env, "verA", "A", "1.0.0", "a.jar", jar_a, deps)
}

pub(crate) fn named_b_jar_version(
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

pub(crate) fn version_jar_path(env: &ModrinthEnv, version: &serde_json::Value) -> String {
    let url = version["files"][0]["url"].as_str().unwrap().to_string();
    url.strip_prefix(env.server.url().as_str())
        .unwrap()
        .to_string()
}

pub(crate) async fn mock_install_env(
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

pub(crate) fn parsed_version(value: serde_json::Value) -> ModrinthVersion {
    serde_json::from_value(value).unwrap()
}

pub(crate) async fn mock_version_env(
    env: &mut ModrinthEnv,
    version: serde_json::Value,
    jar: &[u8],
) {
    mock_install_env(env, version, jar, 1).await;
}

pub(crate) async fn mock_pinned_version(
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

pub(crate) fn manifest_entry_with(
    project: &str,
    slug: Option<&str>,
    filename: &str,
    sha1: &str,
    version_id: &str,
    version_number: &str,
) -> ManifestEntry {
    ManifestEntry {
        project_id: project.to_string(),
        slug: slug.map(str::to_string),
        title: format!("Mod {project}"),
        icon_url: None,
        filename: filename.to_string(),
        sha1: sha1.to_string(),
        version_id: version_id.to_string(),
        version_number: version_number.to_string(),
    }
}

pub(crate) fn manifest_entry(
    project: &str,
    sha1: &str,
    version_id: &str,
    version_number: &str,
) -> ManifestEntry {
    manifest_entry_with(
        project,
        None,
        &format!("{project}.jar"),
        sha1,
        version_id,
        version_number,
    )
}

pub(crate) async fn mock_foreign_version_files(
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
