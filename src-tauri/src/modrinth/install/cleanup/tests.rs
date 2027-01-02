use super::super::test_support::*;
use super::*;

#[tokio::test]
async fn cleanup_removes_only_jars_outside_the_keep_set() {
    let (_env, ctx) = seed_cleanup_env(
        "modrinth_cleanup_keep",
        "Keep",
        &[
            ("Old.jar", "old mod"),
            ("Disabled.JAR", "upper case extension"),
            ("notes.txt", "user notes"),
            ("download.jar.part", "staging"),
        ],
    )
    .await;
    tokio::fs::create_dir_all(ctx.mods_dir.join("nested"))
        .await
        .expect("подпапка");

    let report = cleanup_mods_outside_set(&ctx, &keep_set(&["Keep"]))
        .await
        .expect("очистка папки модов");

    assert_eq!(
        report.removed,
        vec!["Disabled.JAR".to_string(), "Old.jar".to_string()]
    );
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(ctx.mods_dir.join("Keep.jar").exists());
    assert!(!ctx.mods_dir.join("Old.jar").exists());
    assert!(!ctx.mods_dir.join("Disabled.JAR").exists());
    assert!(ctx.mods_dir.join("notes.txt").exists());
    assert!(ctx.mods_dir.join("download.jar.part").exists());
    assert!(ctx.mods_dir.join("nested").is_dir());
}

#[tokio::test]
async fn cleanup_skips_when_no_keep_filenames_resolve() {
    let (_env, ctx) = seed_cleanup_env(
        "modrinth_cleanup_empty_keep",
        "Keep",
        &[("Old.jar", "old mod")],
    )
    .await;

    let report = cleanup_mods_outside_set(&ctx, &keep_set(&["Unknown"]))
        .await
        .expect("очистка без известных проектов");

    assert!(report.removed.is_empty());
    assert!(
        ctx.mods_dir.join("Old.jar").exists(),
        "папка не должна вычищаться"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn cleanup_reports_files_it_could_not_remove() {
    let (_env, ctx) =
        seed_cleanup_env("modrinth_cleanup_busy", "Keep", &[("Busy.jar", "busy mod")]).await;
    set_dir_permissions(&ctx.mods_dir, 0o555);

    let report = cleanup_mods_outside_set(&ctx, &keep_set(&["Keep"]))
        .await
        .expect("ошибки удаления не должны валить очистку");
    set_dir_permissions(&ctx.mods_dir, 0o755);

    assert!(report.removed.is_empty());
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].0, "Busy.jar");
    assert!(ctx.mods_dir.join("Busy.jar").exists());
}

#[tokio::test]
async fn cleanup_drops_manifest_entries_of_removed_files() {
    let (_env, ctx) = seeded_env(
        "modrinth_cleanup_manifest",
        vec![
            (
                "Keep",
                manifest_entry("Keep", "hash-keep", "verKeep", "1.0.0"),
            ),
            ("Old", manifest_entry("Old", "hash-old", "verOld", "0.1.0")),
        ],
    )
    .await;
    tokio::fs::create_dir_all(&ctx.mods_dir)
        .await
        .expect("создание папки модов");
    tokio::fs::write(ctx.mods_dir.join("Keep.jar"), b"kept mod")
        .await
        .expect("запись мода из набора");
    tokio::fs::write(ctx.mods_dir.join("Old.jar"), b"old mod")
        .await
        .expect("запись лишнего мода");

    cleanup_mods_outside_set(&ctx, &keep_set(&["Keep"]))
        .await
        .expect("очистка папки модов");

    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(manifest.mods.contains_key("Keep"));
    assert!(!manifest.mods.contains_key("Old"));
}

#[tokio::test]
async fn check_updates_reports_newer_and_same_versions_in_one_batch() {
    let (mut env, ctx) = seeded_env(
        "modrinth_check_updates",
        vec![
            ("A", manifest_entry("A", "hash-a", "verA1", "1.0.0")),
            ("B", manifest_entry("B", "hash-b", "verB1", "2.0.0")),
            ("C", manifest_entry("C", "hash-c", "verC1", "3.0.0")),
        ],
    )
    .await;

    let batch_mock = env
        .server
        .mock("POST", "/v2/version_files/update")
        .match_body(Matcher::PartialJsonString(
            json!({
                "algorithm": "sha1",
                "loaders": ["fabric"],
                "game_versions": ["1.21.1"]
            })
            .to_string(),
        ))
        .with_status(200)
        .with_body(
            json!({
                "hash-a": {"id": "verA2", "project_id": "A", "version_number": "1.1.0", "version_type": "release", "dependencies": [], "files": []},
                "hash-b": {"id": "verB1", "project_id": "B", "version_number": "2.0.0", "version_type": "release", "dependencies": [], "files": []}
            })
            .to_string(),
        )
        .expect(1)
        .create_async()
        .await;

    let by_project = updates_by_project(&ctx).await;
    assert_eq!(by_project.len(), 3, "каждый мод должен попасть в отчёт");
    assert_eq!(
        by_project.get("A").and_then(|v| v.as_deref()),
        Some("1.1.0"),
        "новая версия на сервере — обновление доступно"
    );
    assert_eq!(
        by_project.get("B"),
        Some(&None),
        "та же версия не должна считаться обновлением"
    );
    assert_eq!(
        by_project.get("C"),
        Some(&None),
        "хеш, неизвестный Modrinth, — это отсутствие данных, а не обновление"
    );
    batch_mock.assert_async().await;
}

#[tokio::test]
async fn check_updates_requests_only_releases_and_suppresses_non_release_suggestions() {
    let (mut env, ctx) = seeded_env(
        "modrinth_check_updates_release_only",
        vec![
            ("A", manifest_entry("A", "hash-a", "verA1", "1.0.0")),
            ("B", manifest_entry("B", "hash-b", "verB1", "2.0.0")),
            ("D", manifest_entry("D", "hash-d", "verD1", "4.0.0")),
        ],
    )
    .await;

    let batch_mock = env
        .server
        .mock("POST", "/v2/version_files/update")
        .match_body(Matcher::PartialJsonString(
            json!({"version_types": ["release"]}).to_string(),
        ))
        .with_status(200)
        .with_body(
            json!({
                "hash-a": {"id": "verA1", "project_id": "A", "version_number": "1.0.0", "version_type": "release", "dependencies": [], "files": []},
                "hash-b": {"id": "verB2", "project_id": "B", "version_number": "2.1.0", "version_type": "release", "dependencies": [], "files": []},
                "hash-d": {"id": "verD2", "project_id": "D", "version_number": "4.1.0-beta", "version_type": "beta", "dependencies": [], "files": []}
            })
            .to_string(),
        )
        .expect(1)
        .create_async()
        .await;

    let by_project = updates_by_project(&ctx).await;
    assert_eq!(
        by_project.get("A"),
        Some(&None),
        "установленная версия совпадает с предложенной — обновления нет"
    );
    assert_eq!(
        by_project.get("B").and_then(|v| v.as_deref()),
        Some("2.1.0"),
        "свежий релиз показывается как обновление"
    );
    assert_eq!(
        by_project.get("D"),
        Some(&None),
        "beta-подсказка подавляется: установщик выбирает только релизы, иначе обновление показывается вечно"
    );
    batch_mock.assert_async().await;
}

#[tokio::test]
async fn check_updates_errors_when_api_fails() {
    let mut env = ModrinthEnv::acquire("modrinth_check_updates_fail").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    env.server
        .mock("POST", "/v2/version_files/update")
        .match_query(Matcher::Any)
        .with_status(429)
        .with_header("Retry-After", "0")
        .create_async()
        .await;

    let error = check_updates(&ctx)
        .await
        .expect_err("сбой API не должен выглядеть как «обновлений нет»");
    assert!(
        error
            .to_string()
            .contains("Не удалось проверить обновления"),
        "ошибка должна объяснять, что проверка не состоялась: {error:#}"
    );
}

#[tokio::test]
async fn check_updates_with_empty_manifest_queries_nothing() {
    let env = ModrinthEnv::acquire("modrinth_check_updates_empty").await;
    let ctx = env.install_ctx();

    let updates = check_updates(&ctx).await.expect("пустой манифест");

    assert!(updates.is_empty());
}

#[tokio::test]
async fn uninstall_project_removes_file_and_manifest_entry() {
    let (_env, ctx) = seeded_env(
        "modrinth_uninstall",
        vec![
            ("A", manifest_entry("A", "hash-a", "verA1", "1.0.0")),
            ("B", manifest_entry("B", "hash-b", "verB1", "2.0.0")),
        ],
    )
    .await;
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
    tokio::fs::write(ctx.mods_dir.join("A.jar"), b"a")
        .await
        .unwrap();
    tokio::fs::write(ctx.mods_dir.join("B.jar"), b"b")
        .await
        .unwrap();

    uninstall_project(&ctx, "A").await.expect("удаление мода");

    assert!(
        !ctx.mods_dir.join("A.jar").exists(),
        "файл удалённого мода должен быть убран"
    );
    assert!(ctx.mods_dir.join("B.jar").exists());

    assert_manifest_keys(&ctx, "A", "B").await;
}

#[tokio::test]
async fn uninstall_project_errors_for_unknown_project() {
    let env = ModrinthEnv::acquire("modrinth_uninstall_unknown").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    let error = uninstall_project(&ctx, "Unknown")
        .await
        .expect_err("неустановленный мод не удаляется");
    assert!(
        error.to_string().contains("не установлен"),
        "ошибка должна объяснять, что мод не установлен: {error}"
    );
}

#[tokio::test]
async fn uninstall_project_rejects_unsafe_filename() {
    let env = ModrinthEnv::acquire("modrinth_unsafe_uninstall").await;
    let ctx = env.install_ctx();
    let mut unsafe_entry = manifest_entry("A", "hash-a", "verA1", "1.0.0");
    unsafe_entry.filename = "../evil.jar".to_string();
    seed_mod_manifest(&ctx, vec![("A", unsafe_entry)]).await;

    let result = uninstall_project(&ctx, "A").await;
    assert!(result.is_err(), "traversal-имя файла должно отклоняться");
    assert!(
        !ctx.mods_dir
            .parent()
            .expect("каталог проекта")
            .join("evil.jar")
            .exists(),
        "удаление не должно выходить за пределы mods"
    );
}

#[tokio::test]
async fn uninstall_project_tolerates_missing_file() {
    let env = ModrinthEnv::acquire("modrinth_uninstall_no_file").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    uninstall_project(&ctx, "A")
        .await
        .expect("отсутствующий файл не должен ломать удаление");

    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(manifest.mods.is_empty(), "запись из манифеста убирается");
}

#[tokio::test]
async fn uninstall_keeps_file_tracked_by_other_project() {
    let env = ModrinthEnv::acquire("modrinth_uninstall_foreign").await;
    let ctx = env.install_ctx();
    let shared_content = b"shared jar".to_vec();
    let mut entry_a = manifest_entry("A", &sha1_hex(&shared_content), "verA1", "1.0.0");
    entry_a.filename = "shared.jar".to_string();
    let mut entry_b = manifest_entry("B", &sha1_hex(&shared_content), "verB1", "2.0.0");
    entry_b.filename = "shared.jar".to_string();
    seed_mod_manifest(&ctx, vec![("A", entry_a), ("B", entry_b)]).await;
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
    tokio::fs::write(ctx.mods_dir.join("shared.jar"), &shared_content)
        .await
        .unwrap();

    uninstall_project(&ctx, "A").await.expect("удаление мода A");

    assert!(
        ctx.mods_dir.join("shared.jar").exists(),
        "файл, отслеживаемый другим project_id, должен остаться после удаления A"
    );
    assert_manifest_keys(&ctx, "A", "B").await;
}
