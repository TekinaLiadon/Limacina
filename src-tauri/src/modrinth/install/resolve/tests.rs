use super::super::test_support::*;
use super::*;
use crate::modrinth::install::{install_project, load_manifest};

#[test]
fn pick_version_prefers_release_over_beta() {
    let beta = parsed_version(
        json!({"id": "beta", "project_id": "A", "version_number": "0.9", "version_type": "beta", "dependencies": [], "files": []}),
    );
    let release = parsed_version(
        json!({"id": "release", "project_id": "A", "version_number": "1.0", "version_type": "release", "dependencies": [], "files": []}),
    );
    assert_eq!(pick_version(&[beta, release]).unwrap().id, "release");
}

#[test]
fn pick_version_picks_newest_release_regardless_of_response_order() {
    let release_old = parsed_version(json!({
        "id": "verOld", "project_id": "A", "version_number": "1.0.0",
        "version_type": "release", "dependencies": [], "files": [],
        "date_published": "2023-06-01T00:00:00Z"
    }));
    let release_new = parsed_version(json!({
        "id": "verNew", "project_id": "A", "version_number": "2.0.0",
        "version_type": "release", "dependencies": [], "files": [],
        "date_published": "2025-06-01T00:00:00Z"
    }));
    let beta_newer = parsed_version(json!({
        "id": "verBeta", "project_id": "A", "version_number": "2.1.0-beta",
        "version_type": "beta", "dependencies": [], "files": [],
        "date_published": "2025-12-01T00:00:00Z"
    }));

    assert_eq!(
        pick_version(&[release_old.clone(), release_new.clone(), beta_newer.clone()])
            .unwrap()
            .id,
        "verNew",
        "свежий релиз выбирается по date_published, более новая beta не выигрывает"
    );
    assert_eq!(
        pick_version(&[beta_newer.clone(), release_new.clone(), release_old.clone()])
            .unwrap()
            .id,
        "verNew",
        "порядок ответа API не влияет на выбор"
    );

    let no_date = parsed_version(json!({
        "id": "verNoDate", "project_id": "A", "version_number": "3.0.0",
        "version_type": "release", "dependencies": [], "files": []
    }));
    assert_eq!(
        pick_version(&[release_new.clone(), no_date]).unwrap().id,
        "verNew",
        "версия без date_published не должна выигрывать у датированной"
    );

    let beta_a = parsed_version(json!({
        "id": "verBetaA", "project_id": "A", "version_number": "0.9.0",
        "version_type": "beta", "dependencies": [], "files": [],
        "date_published": "2024-01-01T00:00:00Z"
    }));
    let beta_b = parsed_version(json!({
        "id": "verBetaB", "project_id": "A", "version_number": "0.9.1",
        "version_type": "alpha", "dependencies": [], "files": [],
        "date_published": "2024-01-01T00:00:00Z"
    }));
    assert_eq!(
        pick_version(&[beta_b.clone(), beta_a.clone()]).unwrap().id,
        pick_version(&[beta_a, beta_b]).unwrap().id,
        "при равных датах выбор должен быть стабильным независимо от порядка"
    );
}

#[tokio::test]
async fn install_uses_pinned_dependency_version() {
    let mut env = ModrinthEnv::acquire("modrinth_dep_pinned").await;

    let jar_a = b"mod a jar".to_vec();
    let jar_b1 = b"mod b v1".to_vec();
    let jar_b2 = b"mod b v2".to_vec();
    let version_a = a_version(&env, &jar_a, required_dep("B", Some("verB1")));
    let version_b1 = named_b_jar_version(&env, "verB1", "1.0.0", &jar_b1);

    mock_pinned_dependency_env(&mut env, version_a, "verB1", &version_b1, &jar_b2, &jar_a).await;
    mock_cdn_jar(&mut env, "/cdn/b-1.0.0.jar", &jar_b1).await;

    let ctx = env.install_ctx();
    install_project(&ctx, "A", None)
        .await
        .expect("установка с закреплённой зависимостью");

    assert_eq!(
        std::fs::read(ctx.mods_dir.join("B-1.0.0.jar")).expect("jar закреплённой зависимости"),
        jar_b1,
        "dependency.version_id должен ставиться вместо свежего релиза"
    );
    assert!(
        !ctx.mods_dir.join("B-2.0.0.jar").exists(),
        "свежий релиз не должен подменять закреплённую версию зависимости"
    );
    assert_eq!(manifest_entry_of(&ctx, "B").await.version_number, "1.0.0");
}

#[tokio::test]
async fn install_falls_back_to_latest_when_pinned_dependency_incompatible() {
    let mut env = ModrinthEnv::acquire("modrinth_dep_pinned_fallback").await;

    let jar_b2 = b"mod b v2".to_vec();
    let version_a = a_version(&env, b"mod a jar", required_dep("B", Some("verBOld")));
    let version_b_old = incompatible_b_version(&env, b"mod b old");

    mock_pinned_dependency_env(
        &mut env,
        version_a,
        "verBOld",
        &version_b_old,
        &jar_b2,
        b"mod a jar",
    )
    .await;

    let ctx = env.install_ctx();
    install_project(&ctx, "A", None)
        .await
        .expect("несовместимый пин зависимости заменяется свежим релизом");

    assert_eq!(
        std::fs::read(ctx.mods_dir.join("B-2.0.0.jar")).expect("jar свежего релиза"),
        jar_b2,
        "фолбэк должен выбрать свежий совместимый релиз"
    );
    assert_eq!(manifest_entry_of(&ctx, "B").await.version_number, "2.0.0");
}

#[tokio::test]
async fn unpinned_dependency_keeps_installed_compatible_version() {
    let mut env = ModrinthEnv::acquire("modrinth_dep_unpinned_keep").await;

    let jar_a = b"mod a jar".to_vec();
    let jar_b1 = b"mod b v1".to_vec();
    let jar_b2 = b"mod b v2".to_vec();

    let version_a = a_version(&env, &jar_a, required_dep("B", None));
    let version_b1 = named_b_jar_version(&env, "verB1", "1.0.0", &jar_b1);

    mock_pinned_dependency_env(&mut env, version_a, "verB1", &version_b1, &jar_b2, &jar_a).await;

    let ctx = seed_installed_dependency(&env, "B-1.0.0.jar", "verB1", "1.0.0", &jar_b1).await;

    let report = install_project(&ctx, "A", None)
        .await
        .expect("установка мода с неприпинённой зависимостью");

    assert_eq!(
        report.installed,
        vec!["A.jar".to_string()],
        "зависимость не должна перекачиваться при сохранённой версии"
    );
    assert_eq!(
        report.skipped,
        vec!["B-1.0.0.jar".to_string()],
        "установленная совместимая зависимость пропускается по sha1"
    );
    assert_eq!(
        std::fs::read(ctx.mods_dir.join("B-1.0.0.jar")).expect("jar зависимости"),
        jar_b1,
        "неприпинённая зависимость не должна заменять установленную совместимую версию"
    );
    assert!(
        !ctx.mods_dir.join("B-2.0.0.jar").exists(),
        "свежий релиз зависимости не должен ставиться поверх совместимой"
    );
    let entry = manifest_entry_of(&ctx, "B").await;
    assert_eq!(entry.version_id, "verB1");
    assert_eq!(entry.version_number, "1.0.0");
    assert_eq!(entry.filename, "B-1.0.0.jar");
    assert_eq!(entry.sha1, sha1_hex(&jar_b1));
}

#[tokio::test]
async fn unpinned_dependency_replaces_incompatible_installed_version() {
    let mut env = ModrinthEnv::acquire("modrinth_dep_unpinned_incompatible").await;

    let jar_a = b"mod a jar".to_vec();
    let jar_b_old = b"mod b old".to_vec();
    let jar_b2 = b"mod b v2".to_vec();

    let version_a = a_version(&env, &jar_a, required_dep("B", None));
    let version_b_old = incompatible_b_version(&env, &jar_b_old);

    mock_pinned_dependency_env(
        &mut env,
        version_a,
        "verBOld",
        &version_b_old,
        &jar_b2,
        &jar_a,
    )
    .await;

    let ctx = seed_installed_dependency(&env, "B-0.9.0.jar", "verBOld", "0.9.0", &jar_b_old).await;

    install_project(&ctx, "A", None)
        .await
        .expect("несовместимая установленная зависимость заменяется свежим релизом");

    assert_eq!(
        std::fs::read(ctx.mods_dir.join("B-2.0.0.jar")).expect("jar свежего релиза"),
        jar_b2
    );
    assert!(
        !ctx.mods_dir.join("B-0.9.0.jar").exists(),
        "несовместимая версия зависимости вытесняется"
    );
    assert_eq!(manifest_entry_of(&ctx, "B").await.version_number, "2.0.0");
}

#[tokio::test]
async fn install_blocked_by_incompatible_dependency() {
    let mut env = ModrinthEnv::acquire("modrinth_install_incompatible").await;

    let jar_a = b"mod a jar".to_vec();
    let version_a = a_version(
        &env,
        &jar_a,
        json!([{
            "version_id": null,
            "project_id": "B",
            "file_name": null,
            "dependency_type": "incompatible"
        }]),
    );
    mock_version_list(&mut env, version_a).await;

    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("B", manifest_entry("B", "hash-b", "verB1", "2.0.0"))],
    )
    .await;
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();

    let error = install_project(&ctx, "A", None)
        .await
        .expect_err("конфликт с установленным модом должен блокировать установку");

    let message = error.to_string();
    assert!(
        message.contains("несовместим") && message.contains("Mod B"),
        "ошибка должна называть конфликт: {message}"
    );
    assert!(
        mods_dir_file_names(&ctx).is_empty(),
        "при конфликте ничего не должно скачиваться"
    );
    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(
        manifest.mods.contains_key("B"),
        "манифест не должен меняться при блокировке"
    );
}

#[tokio::test]
async fn optional_dependencies_are_not_installed() {
    let mut env = ModrinthEnv::acquire("modrinth_dep_optional_ignored").await;

    let jar_a = b"mod a jar".to_vec();
    let version_a = a_version(
        &env,
        &jar_a,
        json!([{
            "version_id": null,
            "project_id": "B",
            "file_name": null,
            "dependency_type": "optional"
        }]),
    );
    mock_version_list(&mut env, version_a).await;
    mock_cdn_jar(&mut env, "/cdn/a.jar", &jar_a).await;

    let ctx = env.install_ctx();
    let report = install_project(&ctx, "A", None)
        .await
        .expect("установка мода с optional-зависимостью");

    assert_eq!(report.installed, vec!["A.jar".to_string()]);
    assert_eq!(mods_dir_file_names(&ctx), vec!["A.jar".to_string()]);
    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(manifest.mods.contains_key("A"));
    assert!(
        !manifest.mods.contains_key("B"),
        "optional-зависимость не должна ставиться автоматически"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn install_resolves_independent_dependencies_in_parallel() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let mut env = ModrinthEnv::acquire("modrinth_dep_fanout").await;

    let deps = ["B", "C", "D", "E"];
    let version_a = version_json(
        "verA",
        "A",
        "1.0.0",
        format!("{}/cdn/a.jar", env.server.url()),
        sha1_hex(b"mod a jar"),
        b"mod a jar".len() as u64,
        json!(deps
            .iter()
            .map(|dep| json!({
                "version_id": null,
                "project_id": dep,
                "file_name": null,
                "dependency_type": "required"
            }))
            .collect::<Vec<_>>()),
    );

    env.server
        .mock("GET", "/v2/project/A/version")
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body(json!([version_a]).to_string())
        .create_async()
        .await;
    let active = Arc::new(AtomicUsize::new(0));
    let max_active = Arc::new(AtomicUsize::new(0));
    for dep in deps {
        let jar = format!("mod {dep} jar");
        let version = version_json(
            &format!("ver{dep}"),
            dep,
            "1.0.0",
            format!("{}/cdn/{dep}.jar", env.server.url()),
            sha1_hex(jar.as_bytes()),
            jar.len() as u64,
            json!([]),
        );
        let active = Arc::clone(&active);
        let max_active = Arc::clone(&max_active);
        let body = json!([version]).to_string();
        env.server
            .mock("GET", format!("/v2/project/{dep}/version").as_str())
            .match_query(Matcher::Any)
            .with_chunked_body(move |writer| {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                max_active.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(300));
                writer.write_all(body.as_bytes())?;
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(())
            })
            .create_async()
            .await;
        env.server
            .mock("GET", format!("/cdn/{dep}.jar").as_str())
            .with_status(200)
            .with_body(jar.as_bytes())
            .create_async()
            .await;
    }
    env.server
        .mock("GET", "/v2/projects")
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body(
            json!(["A", "B", "C", "D", "E"]
                .iter()
                .map(|id| project_json(id, &format!("Mod {id}")))
                .collect::<Vec<_>>())
            .to_string(),
        )
        .create_async()
        .await;
    mock_cdn_jar(&mut env, "/cdn/a.jar", b"mod a jar").await;

    let ctx = env.install_ctx();
    install_project(&ctx, "A", None)
        .await
        .expect("установка с параллельным резолвом зависимостей");

    let observed = max_active.load(Ordering::SeqCst);
    assert!(
            observed >= 2,
            "независимые зависимости должны резолвиться с ограниченным fan-out: одновременно было {observed}"
        );
    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert_eq!(
        manifest.mods.len(),
        5,
        "все зависимости должны быть установлены"
    );
}

#[tokio::test]
async fn install_falls_back_to_version_name_when_projects_fail() {
    let mut env = ModrinthEnv::acquire("modrinth_install_projects_fail").await;

    let version_a = a_version(&env, b"mod a jar", json!([]));
    mock_project_versions(&mut env, "A", &[version_a]).await;
    env.server
        .mock("GET", "/v2/projects")
        .match_query(Matcher::Any)
        .with_status(429)
        .with_header("Retry-After", "0")
        .create_async()
        .await;
    mock_cdn_jar(&mut env, "/cdn/a.jar", b"mod a jar").await;

    let ctx = env.install_ctx();
    install_project(&ctx, "A", None)
        .await
        .expect("сбой данных проекта не должен ронять установку");

    let entry = manifest_entry_of(&ctx, "A").await;
    assert_eq!(
        entry.title, "Mod A",
        "без данных проекта используется имя версии, а не пустая строка"
    );
}

#[tokio::test]
async fn install_pinned_incompatible_version_rejected_before_download() {
    let mut env = ModrinthEnv::acquire("modrinth_install_pinned_incompatible").await;

    let mut version_old = version_json(
        "verOld",
        "A",
        "0.5.0",
        format!("{}/cdn/a-old.jar", env.server.url()),
        sha1_hex(b"mod a old"),
        10,
        json!([]),
    );
    version_old["game_versions"] = json!(["1.20.1"]);
    version_old["files"][0]["filename"] = json!("A-0.5.0.jar");

    env.server
        .mock("GET", "/v2/version/verOld")
        .with_status(200)
        .with_body(version_old.to_string())
        .create_async()
        .await;

    let ctx = env.install_ctx();
    let error = install_project(&ctx, "A", Some("verOld"))
        .await
        .expect_err("несовместимая версия не должна ставиться");

    assert!(
        error.to_string().contains("несовместима"),
        "ошибка должна объяснять несовместимость с профилем: {error:#}"
    );
    assert!(
        !ctx.mods_dir.join("A-0.5.0.jar").exists(),
        "скачивание несовместимой версии не должно начинаться"
    );
    assert!(load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста")
        .mods
        .is_empty());
}

#[tokio::test]
async fn install_pinned_version_of_other_project_is_rejected() {
    let mut env = ModrinthEnv::acquire("modrinth_install_pinned_foreign").await;

    let version_b = version_json(
        "verB",
        "B",
        "1.0.0",
        format!("{}/cdn/b.jar", env.server.url()),
        sha1_hex(b"mod b jar"),
        10,
        json!([]),
    );
    env.server
        .mock("GET", "/v2/version/verB")
        .with_status(200)
        .with_body(version_b.to_string())
        .create_async()
        .await;

    let ctx = env.install_ctx();
    let error = install_project(&ctx, "A", Some("verB"))
        .await
        .expect_err("версия чужого проекта не должна ставиться");

    assert!(
        error.to_string().contains("принадлежит моду B"),
        "ошибка должна называть чужой проект версии: {error:#}"
    );
    assert!(load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста")
        .mods
        .is_empty());
}

#[tokio::test]
async fn fetch_project_version_without_project_id_allows_foreign_version() {
    let mut env = ModrinthEnv::acquire("modrinth_fetch_version_any").await;
    let version = version_json(
        "verB",
        "B",
        "1.0.0",
        format!("{}/cdn/b.jar", env.server.url()),
        sha1_hex(b"mod b jar"),
        10,
        json!([]),
    );
    mock_single_version(&mut env, "verB", &version).await;

    let fetched = fetch_project_version("verB", None, "зависимости мода", Some("зависимости"))
        .await
        .expect("версия без указанного проекта возвращается");

    assert_eq!(fetched.id, "verB");
    assert_eq!(fetched.project_id, "B");
}

#[tokio::test]
async fn fetch_project_version_dependency_rejects_foreign_project() {
    let mut env = ModrinthEnv::acquire("modrinth_fetch_version_dependency_foreign").await;
    let version = version_json(
        "verB",
        "B",
        "1.0.0",
        format!("{}/cdn/b.jar", env.server.url()),
        sha1_hex(b"mod b jar"),
        10,
        json!([]),
    );
    mock_single_version(&mut env, "verB", &version).await;

    let error = fetch_project_version("verB", Some("A"), "зависимости мода", Some("зависимости"))
        .await
        .expect_err("чужая версия зависимости отклоняется");

    assert_eq!(
        error.to_string(),
        "Modrinth: Версия verB зависимости принадлежит моду B, а не A"
    );
}

#[tokio::test]
async fn fetch_project_version_pinned_rejects_foreign_project() {
    let mut env = ModrinthEnv::acquire("modrinth_fetch_version_pinned_foreign").await;
    let version = version_json(
        "verB",
        "B",
        "1.0.0",
        format!("{}/cdn/b.jar", env.server.url()),
        sha1_hex(b"mod b jar"),
        10,
        json!([]),
    );
    mock_single_version(&mut env, "verB", &version).await;

    let error = fetch_project_version("verB", Some("A"), "мода A", None)
        .await
        .expect_err("версия чужого проекта отклоняется");

    assert_eq!(
        error.to_string(),
        "Modrinth: Версия verB принадлежит моду B, а не A"
    );
}

#[tokio::test]
async fn fetch_project_version_wraps_api_error_with_what() {
    let mut env = ModrinthEnv::acquire("modrinth_fetch_version_api_error").await;
    env.server
        .mock("GET", "/v2/version/verMissing")
        .with_status(404)
        .create_async()
        .await;

    let error = fetch_project_version("verMissing", Some("A"), "мода A", None)
        .await
        .expect_err("сбой API должен возвращать ошибку");

    assert!(
        error
            .to_string()
            .starts_with("Modrinth: Не удалось получить версию verMissing мода A: "),
        "ошибка должна сохранять контекст запроса версии: {error:#}"
    );
}
