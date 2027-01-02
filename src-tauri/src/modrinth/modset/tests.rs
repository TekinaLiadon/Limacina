use super::*;
use crate::modrinth::install::{load_manifest, save_manifest};
use crate::modrinth::structs::{ManifestEntry, ModrinthManifest};
use crate::modrinth::test_support::{
    manifest_entry_with as manifest_entry, project_json, record, version_json, ModrinthEnv,
};
use crate::test_support::{sha1_hex, LauncherDirGuard};
use mockito::{Matcher, ServerGuard};

fn serialized(mods: &[ModsetRecord]) -> String {
    std::str::from_utf8(&serialize_modset(mods).expect("сериализация набора"))
        .expect("utf8")
        .to_string()
}

#[test]
fn serialize_then_parse_roundtrips_records() {
    let records = vec![
        record(
            MODSET_SOURCE,
            Some("AANobbMI"),
            Some("sodium"),
            Some("verA"),
        ),
        record(MODSET_SOURCE, None, Some("fabric-api"), None),
    ];
    let content = serialized(&records);

    assert!(content.contains("\"format_version\": 1"));
    assert!(!content.contains("null"), "пустые поля не сериализуются");

    let parsed = parse_modset(&content).expect("парс набора");
    assert_eq!(parsed.format_version, MODSET_FORMAT_VERSION);
    assert_eq!(parsed.entries.len(), 2);
    assert_eq!(parsed.entries[0].source, MODSET_SOURCE);
    assert_eq!(parsed.entries[0].project_id.as_deref(), Some("AANobbMI"));
    assert_eq!(parsed.entries[0].slug.as_deref(), Some("sodium"));
    assert_eq!(parsed.entries[0].version_id.as_deref(), Some("verA"));
    assert_eq!(parsed.entries[0].filename.as_deref(), Some("test-mod.jar"));
    assert_eq!(parsed.entries[0].status, ModsetStatus::Ready);
    assert_eq!(parsed.entries[1].slug.as_deref(), Some("fabric-api"));
    assert_eq!(parsed.entries[1].status, ModsetStatus::Ready);
}

#[test]
fn unknown_fields_are_ignored() {
    let content = r#"{
            "format_version": 1,
            "future_top": {"anything": true},
            "mods": [{
                "source": "modrinth",
                "project_id": "AANobbMI",
                "future_field": 42,
                "title": "Sodium"
            }]
        }"#;
    let parsed = parse_modset(content).expect("неизвестные поля игнорируются");
    assert_eq!(parsed.entries.len(), 1);
    assert_eq!(parsed.entries[0].status, ModsetStatus::Ready);
    assert_eq!(parsed.entries[0].title.as_deref(), Some("Sodium"));
}

#[test]
fn duplicate_project_id_last_record_wins() {
    let records = vec![
        record(MODSET_SOURCE, Some("AAA"), None, Some("ver1")),
        record(MODSET_SOURCE, Some("AAA"), None, Some("ver2")),
    ];
    let parsed = parse_modset(&serialized(&records)).expect("парс");
    assert_eq!(parsed.entries.len(), 1, "дубликат схлопывается");
    assert_eq!(parsed.entries[0].version_id.as_deref(), Some("ver2"));
}

#[test]
fn duplicate_slug_is_merged_case_insensitively() {
    let records = vec![
        record(MODSET_SOURCE, None, Some("Sodium"), Some("ver1")),
        record(MODSET_SOURCE, None, Some("sodium"), Some("ver2")),
    ];
    let parsed = parse_modset(&serialized(&records)).expect("парс");
    assert_eq!(parsed.entries.len(), 1);
    assert_eq!(parsed.entries[0].version_id.as_deref(), Some("ver2"));
}

#[test]
fn broken_files_are_rejected_before_any_network() {
    let oversized = format!(
        "{{\"format_version\":1,\"mods\":[],\"pad\":\"{}\"}}",
        "a".repeat(MODSET_MAX_BYTES)
    );
    let too_many: Vec<ModsetRecord> = (0..=MODSET_MAX_ENTRIES)
        .map(|i| record(MODSET_SOURCE, Some(&format!("proj{i}")), None, None))
        .collect();
    let cases: Vec<(&str, String)> = vec![
        ("не-JSON", "{ не json".to_string()),
        ("не-объект", "[1, 2, 3]".to_string()),
        ("нет format_version", r#"{"mods": []}"#.to_string()),
        (
            "нецелый format_version",
            r#"{"format_version": 1.5, "mods": []}"#.to_string(),
        ),
        (
            "неизвестная format_version",
            r#"{"format_version": 2, "mods": []}"#.to_string(),
        ),
        ("нет mods", r#"{"format_version": 1}"#.to_string()),
        (
            "mods не массив",
            r#"{"format_version": 1, "mods": {}}"#.to_string(),
        ),
        ("лимит байт", oversized),
        ("лимит записей", serialized(&too_many)),
    ];
    for (label, content) in cases {
        let error = parse_modset(&content).err().unwrap_or_else(|| {
            panic!("файл набора ({label}) должен отклоняться");
        });
        assert!(
            matches!(
                error.downcast_ref::<LauncherError>(),
                Some(LauncherError::InvalidInput(_))
            ),
            "({label}) ожидается InvalidInput: {error:#}"
        );
    }
}

#[test]
fn unknown_format_version_names_the_version() {
    let error = parse_modset(r#"{"format_version": 7, "mods": []}"#)
        .err()
        .expect("неизвестная версия формата отклоняется");
    let message = error.to_string();
    assert!(
        message.contains("Неизвестная версия формата набора модов: 7"),
        "{message}"
    );
    assert!(message.contains("обновите лаунчер"), "{message}");
}

#[test]
fn bad_records_are_skipped_not_fatal() {
    let content = r#"{
            "format_version": 1,
            "mods": [
                {"source": "curseforge", "project_id": "BBB"},
                {"source": "modrinth", "title": "без идентификаторов"},
                {"source": "modrinth", "project_id": "../evil"},
                {"source": 42},
                {"source": "modrinth", "project_id": "AAA", "title": "ок"}
            ]
        }"#;
    let parsed = parse_modset(content).expect("проблемные записи не роняют файл");
    assert_eq!(parsed.entries.len(), 5);
    assert_eq!(parsed.entries[0].status, ModsetStatus::Skipped);
    assert!(
        parsed.entries[0]
            .message
            .as_deref()
            .is_some_and(|m| m.contains("curseforge")),
        "{:?}",
        parsed.entries[0].message
    );
    assert_eq!(parsed.entries[1].status, ModsetStatus::Skipped);
    assert!(
        parsed.entries[1]
            .message
            .as_deref()
            .is_some_and(|m| m.contains("project_id")),
        "{:?}",
        parsed.entries[1].message
    );
    assert_eq!(parsed.entries[2].status, ModsetStatus::Skipped);
    assert!(
        parsed.entries[2]
            .message
            .as_deref()
            .is_some_and(|m| m.contains("идентификатор")),
        "{:?}",
        parsed.entries[2].message
    );
    assert_eq!(parsed.entries[3].status, ModsetStatus::Skipped);
    assert!(
        parsed.entries[3]
            .message
            .as_deref()
            .is_some_and(|m| m.contains("разобрать")),
        "{:?}",
        parsed.entries[3].message
    );
    assert_eq!(parsed.entries[4].status, ModsetStatus::Ready);
}

struct Env {
    _dir: LauncherDirGuard,
    server: ServerGuard,
    ctx: InstallContext,
}

impl Env {
    async fn acquire(label: &str) -> Self {
        let env = ModrinthEnv::acquire(label).await;
        let ctx = env.install_ctx();
        Self {
            _dir: env.dir,
            server: env.server,
            ctx,
        }
    }

    fn version_json(
        &self,
        id: &str,
        project_id: &str,
        number: &str,
        filename: &str,
        jar: &[u8],
        deps: serde_json::Value,
    ) -> serde_json::Value {
        let mut version = version_json(
            id,
            project_id,
            number,
            format!("{}/cdn/{filename}", self.server.url()),
            sha1_hex(jar),
            jar.len() as u64,
            deps,
        );
        version["files"][0]["filename"] = serde_json::json!(filename);
        version
    }

    async fn mock_get(&mut self, path: &str, body: serde_json::Value) {
        self.server
            .mock("GET", path)
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(body.to_string())
            .create_async()
            .await;
    }

    async fn mock_cdn(&mut self, filename: &str, jar: &[u8], hits: usize) {
        self.server
            .mock("GET", format!("/cdn/{filename}").as_str())
            .with_status(200)
            .with_body(jar)
            .expect(hits)
            .create_async()
            .await;
    }

    async fn seed_manifest(&self, mods: Vec<(&str, ManifestEntry)>, known: Vec<String>) {
        if let Some(parent) = self.ctx.manifest_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .expect("создание каталога проекта");
        }
        let manifest = ModrinthManifest {
            mods: mods
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
            known_hashes: known,
        };
        save_manifest(&self.ctx.manifest_path, &manifest)
            .await
            .expect("запись стартового манифеста");
    }

    async fn write_mod(&self, filename: &str, content: &[u8]) {
        tokio::fs::create_dir_all(&self.ctx.mods_dir)
            .await
            .expect("создание каталога модов");
        tokio::fs::write(self.ctx.mods_dir.join(filename), content)
            .await
            .expect("запись файла мода");
    }
}

async fn import_content(mods: serde_json::Value) -> String {
    serde_json::json!({"format_version": 1, "mods": mods}).to_string()
}

async fn mock_single_mod_import(env: &mut Env, jar_a: &[u8]) {
    let version_a = env.version_json(
        "verA",
        "AAA",
        "1.0.0",
        "A.jar",
        jar_a,
        serde_json::json!([]),
    );
    env.mock_get("/v2/version/verA", version_a).await;
    env.mock_get(
        "/v2/projects",
        serde_json::json!([project_json("AAA", "Mod A")]),
    )
    .await;
    env.mock_cdn("A.jar", jar_a, 1).await;
}

async fn import_apply_outcome(
    env: &Env,
    mods: serde_json::Value,
    remove_missing: bool,
) -> ModsetImportOutcome {
    let content = import_content(mods).await;
    import_apply(&env.ctx, &content, remove_missing)
        .await
        .expect("импорт набора")
}

async fn import_apply_records(env: &Env, mods: serde_json::Value) -> Vec<ModsetEntry> {
    import_apply_outcome(env, mods, false).await.entries
}

async fn import_single(env: &Env) -> Vec<ModsetEntry> {
    import_apply_records(
        env,
        serde_json::json!([{"source": "modrinth", "project_id": "AAA", "version_id": "verA"}]),
    )
    .await
}

#[tokio::test]
async fn import_installs_pinned_and_latest_with_dependencies() {
    let mut env = Env::acquire("modset_import_happy").await;
    let jar_a = b"mod a jar".to_vec();
    let jar_b = b"mod b jar".to_vec();
    let jar_c = b"dep c jar".to_vec();
    let version_a = env.version_json(
        "verA",
        "AAA",
        "1.0.0",
        "A-1.0.0.jar",
        &jar_a,
        serde_json::json!([]),
    );
    let version_b = env.version_json(
            "verB",
            "BBB",
            "2.0.0",
            "B.jar",
            &jar_b,
            serde_json::json!([{"version_id": null, "project_id": "CCC", "file_name": null, "dependency_type": "required"}]),
        );
    let version_c = env.version_json(
        "verC",
        "CCC",
        "0.3.0",
        "C.jar",
        &jar_c,
        serde_json::json!([]),
    );

    env.mock_get("/v2/version/verA", version_a).await;
    env.mock_get("/v2/project/b-slug", project_json("BBB", "Mod B"))
        .await;
    env.mock_get("/v2/project/BBB/version", serde_json::json!([version_b]))
        .await;
    env.mock_get("/v2/project/CCC/version", serde_json::json!([version_c]))
        .await;
    env.mock_get(
        "/v2/projects",
        serde_json::json!([
            project_json("AAA", "Mod A"),
            project_json("BBB", "Mod B"),
            project_json("CCC", "Mod C")
        ]),
    )
    .await;
    env.mock_cdn("A-1.0.0.jar", &jar_a, 1).await;
    env.mock_cdn("B.jar", &jar_b, 1).await;
    env.mock_cdn("C.jar", &jar_c, 1).await;

    let entries = import_apply_records(
        &env,
        serde_json::json!([
            {
                "source": "modrinth",
                "project_id": "AAA",
                "version_id": "verA",
                "version_number": "1.0.0",
                "title": "Mod A",
                "filename": "A-1.0.0.jar"
            },
            {
                "source": "modrinth",
                "slug": "b-slug",
                "version_number": "2.0.0",
                "title": "Mod B",
                "filename": "B.jar"
            }
        ]),
    )
    .await;

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].status, ModsetStatus::Installed);
    assert_eq!(entries[1].status, ModsetStatus::Installed);
    assert_eq!(
        std::fs::read(env.ctx.mods_dir.join("A-1.0.0.jar")).expect("jar A"),
        jar_a
    );
    assert_eq!(
        std::fs::read(env.ctx.mods_dir.join("B.jar")).expect("jar B"),
        jar_b
    );
    assert_eq!(
        std::fs::read(env.ctx.mods_dir.join("C.jar")).expect("jar C"),
        jar_c
    );

    let manifest = load_manifest(&env.ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert_eq!(manifest.mods.len(), 3, "зависимость C тоже в манифесте");
    assert_eq!(manifest.mods.get("AAA").expect("A").version_id, "verA");
    assert_eq!(manifest.mods.get("BBB").expect("B").version_number, "2.0.0");
    assert_eq!(manifest.mods.get("CCC").expect("C").version_number, "0.3.0");
}

#[tokio::test]
async fn import_second_run_reports_already_installed_without_redownloads() {
    let mut env = Env::acquire("modset_import_repeat").await;
    let jar_a = b"mod a jar".to_vec();
    mock_single_mod_import(&mut env, &jar_a).await;

    let first = import_single(&env).await;
    assert_eq!(first[0].status, ModsetStatus::Installed);

    let second = import_single(&env).await;
    assert_eq!(second[0].status, ModsetStatus::AlreadyInstalled);
}

#[tokio::test]
async fn import_continues_after_failed_records() {
    let mut env = Env::acquire("modset_import_partial").await;
    let jar_a = b"mod a jar".to_vec();
    env.server
        .mock("GET", "/v2/project/gone-slug")
        .match_query(Matcher::Any)
        .with_status(404)
        .create_async()
        .await;
    mock_single_mod_import(&mut env, &jar_a).await;

    let entries = import_apply_records(
        &env,
        serde_json::json!([
            {"source": "modrinth", "slug": "gone-slug"},
            {"source": "modrinth", "project_id": "AAA", "version_id": "verA"}
        ]),
    )
    .await;

    assert_eq!(entries[0].status, ModsetStatus::Failed);
    assert!(
        entries[0]
            .message
            .as_deref()
            .is_some_and(|m| m.contains("gone-slug")),
        "причина сбоя должна попасть в отчёт: {:?}",
        entries[0].message
    );
    assert_eq!(entries[1].status, ModsetStatus::Installed);
    assert!(env.ctx.mods_dir.join("A.jar").exists());
    let manifest = load_manifest(&env.ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(manifest.mods.contains_key("AAA"));
    assert_eq!(manifest.mods.len(), 1);
}

#[tokio::test]
async fn import_rejects_incompatible_pin_before_download() {
    let mut env = Env::acquire("modset_import_incompatible").await;
    let mut version_old = env.version_json(
        "verOld",
        "OLD",
        "0.5.0",
        "Old.jar",
        b"old jar",
        serde_json::json!([]),
    );
    version_old["game_versions"] = serde_json::json!(["1.20.1"]);
    let jar_a = b"mod a jar".to_vec();

    env.mock_get("/v2/version/verOld", version_old).await;
    mock_single_mod_import(&mut env, &jar_a).await;

    let entries = import_apply_records(
        &env,
        serde_json::json!([
            {"source": "modrinth", "project_id": "OLD", "version_id": "verOld"},
            {"source": "modrinth", "project_id": "AAA", "version_id": "verA"}
        ]),
    )
    .await;

    assert_eq!(entries[0].status, ModsetStatus::Failed);
    assert!(
        entries[0]
            .message
            .as_deref()
            .is_some_and(|m| m.contains("несовместима")),
        "причина должна называть несовместимость: {:?}",
        entries[0].message
    );
    assert!(!env.ctx.mods_dir.join("Old.jar").exists());
    assert_eq!(entries[1].status, ModsetStatus::Installed);
}

#[tokio::test]
async fn import_does_not_touch_network_for_skipped_records() {
    let env = Env::acquire("modset_import_skipped_no_net").await;

    let entries = import_apply_records(
        &env,
        serde_json::json!([
            {"source": "curseforge", "project_id": "AAA"},
            {"source": "modrinth", "project_id": "../../etc/passwd"}
        ]),
    )
    .await;

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].status, ModsetStatus::Skipped);
    assert_eq!(entries[1].status, ModsetStatus::Skipped);
    assert!(
        !env.ctx.mods_dir.exists(),
        "скачиваний быть не должно, каталог модов даже не создаётся"
    );
}

#[tokio::test]
async fn import_counts_skipped_self_and_installed_dependency() {
    let mut env = Env::acquire("modset_import_dep_counts").await;
    let jar_a = b"mod a jar".to_vec();
    let jar_c = b"dep c jar".to_vec();
    let version_a = env.version_json(
            "verA",
            "AAA",
            "1.0.0",
            "A-1.0.0.jar",
            &jar_a,
            serde_json::json!([{"version_id": null, "project_id": "CCC", "file_name": null, "dependency_type": "required"}]),
        );
    let version_c = env.version_json(
        "verC",
        "CCC",
        "0.3.0",
        "C.jar",
        &jar_c,
        serde_json::json!([]),
    );

    env.mock_get("/v2/version/verA", version_a).await;
    env.mock_get("/v2/project/CCC/version", serde_json::json!([version_c]))
        .await;
    env.mock_get(
        "/v2/projects",
        serde_json::json!([project_json("AAA", "Mod A"), project_json("CCC", "Mod C")]),
    )
    .await;
    env.mock_cdn("C.jar", &jar_c, 1).await;

    env.seed_manifest(
        vec![(
            "AAA",
            manifest_entry(
                "AAA",
                None,
                "A-1.0.0.jar",
                &sha1_hex(&jar_a),
                "verA",
                "1.0.0",
            ),
        )],
        Vec::new(),
    )
    .await;
    env.write_mod("A-1.0.0.jar", &jar_a).await;

    let entries = import_single(&env).await;

    assert_eq!(entries[0].status, ModsetStatus::Installed);
    assert_eq!(
        entries[0].message.as_deref(),
        Some("Установлено 1, пропущено 1"),
        "сам мод уже стоял, докачана зависимость: {:?}",
        entries[0].message
    );
    assert!(env.ctx.mods_dir.join("C.jar").exists());
}

#[tokio::test]
async fn import_retries_rate_limited_download() {
    let mut env = Env::acquire("modset_import_retry_429").await;
    let jar_a = b"mod a jar".to_vec();
    let throttled = env
        .server
        .mock("GET", "/cdn/A.jar")
        .with_status(429)
        .expect(1)
        .create_async()
        .await;
    mock_single_mod_import(&mut env, &jar_a).await;

    let entries = import_single(&env).await;

    throttled.assert_async().await;
    assert_eq!(entries[0].status, ModsetStatus::Installed);
    assert_eq!(
        std::fs::read(env.ctx.mods_dir.join("A.jar")).expect("jar после ретрая"),
        jar_a
    );
}

#[tokio::test]
async fn export_includes_bound_records_without_network() {
    let env = Env::acquire("modset_export_bound").await;
    let jar_a = b"mod a jar".to_vec();
    env.seed_manifest(
        vec![(
            "AAA",
            manifest_entry(
                "AAA",
                Some("a-slug"),
                "A.jar",
                &sha1_hex(&jar_a),
                "verA1",
                "1.0.0",
            ),
        )],
        Vec::new(),
    )
    .await;
    env.write_mod("A.jar", &jar_a).await;

    let (mods, unresolved) = export_prepare(&env.ctx).await.expect("подготовка экспорта");

    assert_eq!(mods.len(), 1);
    let bound = &mods[0];
    assert_eq!(bound.source, MODSET_SOURCE);
    assert_eq!(bound.project_id.as_deref(), Some("AAA"));
    assert_eq!(bound.slug.as_deref(), Some("a-slug"));
    assert_eq!(bound.version_id.as_deref(), Some("verA1"));
    assert_eq!(bound.version_number.as_deref(), Some("1.0.0"));
    assert_eq!(bound.title.as_deref(), Some("Mod AAA"));
    assert_eq!(bound.filename.as_deref(), Some("A.jar"));
    assert!(unresolved.is_empty(), "{unresolved:?}");
}

#[tokio::test]
async fn export_classifies_duplicate_and_unbound_files() {
    let mut env = Env::acquire("modset_export_unresolved").await;
    let jar_a = b"mod a jar".to_vec();
    let jar_dup = b"duplicate jar".to_vec();
    let jar_x = b"unknown jar".to_vec();
    env.seed_manifest(
        vec![(
            "AAA",
            manifest_entry("AAA", None, "A.jar", &sha1_hex(&jar_a), "verA1", "1.0.0"),
        )],
        vec![sha1_hex(&jar_dup)],
    )
    .await;
    env.write_mod("A.jar", &jar_a).await;
    env.write_mod("Dup.jar", &jar_dup).await;
    env.write_mod("Unknown.jar", &jar_x).await;
    env.server
        .mock("POST", "/v2/version_files")
        .match_query(Matcher::Any)
        .with_status(429)
        .with_header("Retry-After", "0")
        .create_async()
        .await;

    let (mods, unresolved) = export_prepare(&env.ctx)
        .await
        .expect("сбой привязки не роняет экспорт");

    assert_eq!(mods.len(), 1, "в файл попадает только привязанная запись");

    assert_eq!(unresolved.len(), 2, "{unresolved:?}");
    assert_eq!(unresolved[0].filename, "Dup.jar");
    assert!(
        unresolved[0].reason.contains("дублирует"),
        "{:?}",
        unresolved[0].reason
    );
    assert_eq!(unresolved[1].filename, "Unknown.jar");
    assert!(
        unresolved[1].reason.contains("привязать"),
        "{:?}",
        unresolved[1].reason
    );
}

async fn seed_unrelated_mod(env: &Env, filename: &str, content: &[u8]) {
    let sha1 = sha1_hex(content);
    env.seed_manifest(
        vec![(
            "OLD",
            manifest_entry("OLD", None, filename, &sha1, "verOld", "0.9.0"),
        )],
        Vec::new(),
    )
    .await;
    env.write_mod(filename, content).await;
}

#[tokio::test]
async fn import_with_cleanup_removes_mods_outside_set_and_keeps_dependencies() {
    let mut env = Env::acquire("modset_cleanup_removes").await;
    let jar_a = b"mod a jar".to_vec();
    let jar_dep = b"dep jar".to_vec();
    let version_a = env.version_json(
            "verA",
            "AAA",
            "1.0.0",
            "A.jar",
            &jar_a,
            serde_json::json!([{"version_id": null, "project_id": "DEP", "file_name": null, "dependency_type": "required"}]),
        );
    let version_dep = env.version_json(
        "verDep",
        "DEP",
        "2.0.0",
        "Dep.jar",
        &jar_dep,
        serde_json::json!([]),
    );
    env.mock_get("/v2/version/verA", version_a).await;
    env.mock_get("/v2/project/DEP/version", serde_json::json!([version_dep]))
        .await;
    env.mock_get(
        "/v2/projects",
        serde_json::json!([project_json("AAA", "Mod A"), project_json("DEP", "Dep")]),
    )
    .await;
    env.mock_cdn("A.jar", &jar_a, 1).await;
    env.mock_cdn("Dep.jar", &jar_dep, 1).await;

    let old_jar = b"stale mod jar".to_vec();
    seed_unrelated_mod(&env, "Old.jar", &old_jar).await;
    env.write_mod("notes.txt", b"user notes").await;
    tokio::fs::create_dir_all(env.ctx.mods_dir.join("nested"))
        .await
        .expect("подпапка в mods");
    tokio::fs::write(env.ctx.mods_dir.join("download.jar.part"), b"staging")
        .await
        .expect("staging-файл");

    let outcome = import_apply_outcome(
        &env,
        serde_json::json!([{"source": "modrinth", "project_id": "AAA", "version_id": "verA"}]),
        true,
    )
    .await;

    assert_eq!(outcome.removed, vec!["Old.jar".to_string()]);
    assert!(
        outcome.failed_removals.is_empty(),
        "{:?}",
        outcome.failed_removals
    );
    assert!(!outcome.cleanup_skipped);
    assert!(!env.ctx.mods_dir.join("Old.jar").exists());
    assert!(env.ctx.mods_dir.join("A.jar").exists());
    assert!(
        env.ctx.mods_dir.join("Dep.jar").exists(),
        "зависимость набора должна остаться"
    );
    assert!(
        env.ctx.mods_dir.join("notes.txt").exists(),
        "не-jar не трогаем"
    );
    assert!(
        env.ctx.mods_dir.join("nested").is_dir(),
        "подпапки не трогаем"
    );
    assert!(
        env.ctx.mods_dir.join("download.jar.part").exists(),
        "staging-файлы не трогаем"
    );

    let manifest = load_manifest(&env.ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(
        !manifest.mods.contains_key("OLD"),
        "запись удалённого мода вычищена"
    );
    assert!(manifest.mods.contains_key("AAA"));
    assert!(manifest.mods.contains_key("DEP"));
}

#[tokio::test]
async fn import_without_cleanup_keeps_extra_mods() {
    let mut env = Env::acquire("modset_cleanup_disabled").await;
    let jar_a = b"mod a jar".to_vec();
    mock_single_mod_import(&mut env, &jar_a).await;
    let old_jar = b"stale mod jar".to_vec();
    env.write_mod("Old.jar", &old_jar).await;

    let outcome = import_apply_outcome(
        &env,
        serde_json::json!([{"source": "modrinth", "project_id": "AAA", "version_id": "verA"}]),
        false,
    )
    .await;

    assert!(outcome.removed.is_empty());
    assert!(!outcome.cleanup_skipped);
    assert!(env.ctx.mods_dir.join("Old.jar").exists());
}

#[tokio::test]
async fn import_with_cleanup_skips_when_a_record_failed() {
    let mut env = Env::acquire("modset_cleanup_partial_failure").await;
    env.server
        .mock("GET", "/v2/project/gone-slug")
        .match_query(Matcher::Any)
        .with_status(404)
        .create_async()
        .await;
    let jar_a = b"mod a jar".to_vec();
    mock_single_mod_import(&mut env, &jar_a).await;
    let old_jar = b"stale mod jar".to_vec();
    env.write_mod("Old.jar", &old_jar).await;

    let outcome = import_apply_outcome(
        &env,
        serde_json::json!([
            {"source": "modrinth", "slug": "gone-slug"},
            {"source": "modrinth", "project_id": "AAA", "version_id": "verA"}
        ]),
        true,
    )
    .await;

    assert!(outcome.cleanup_skipped, "при сбое записи чистка запрещена");
    assert!(outcome.removed.is_empty());
    assert!(
        env.ctx.mods_dir.join("Old.jar").exists(),
        "лишние моды остаются при частичном сбое"
    );
}

#[tokio::test]
async fn import_with_cleanup_does_nothing_for_empty_set() {
    let env = Env::acquire("modset_cleanup_empty").await;
    let old_jar = b"stale mod jar".to_vec();
    env.write_mod("Old.jar", &old_jar).await;

    let outcome = import_apply_outcome(&env, serde_json::json!([]), true).await;

    assert!(outcome.removed.is_empty());
    assert!(outcome.cleanup_skipped);
    assert!(
        env.ctx.mods_dir.join("Old.jar").exists(),
        "пустой набор не должен вычищать папку"
    );
}
