use super::super::test_support::*;
use super::*;

#[tokio::test]
async fn load_manifest_defaults_on_missing_file() {
    let dir = LauncherDirGuard::acquire("modrinth_manifest_missing").await;
    let path = dir.project_dir("Test").join("modrinth.json");

    let manifest = load_manifest(&path)
        .await
        .expect("отсутствующий манифест — это пустой манифест");
    assert!(manifest.mods.is_empty());
}

#[tokio::test]
async fn load_manifest_propagates_io_errors() {
    let dir = LauncherDirGuard::acquire("modrinth_manifest_io").await;
    let project_dir = dir.project_dir("Test");
    tokio::fs::create_dir_all(&project_dir).await.unwrap();
    let manifest_path = project_dir.join("modrinth.json");
    tokio::fs::create_dir(&manifest_path).await.unwrap();

    assert!(
        load_manifest(&manifest_path).await.is_err(),
        "ошибка чтения (не NotFound) должна прокидываться"
    );
}

#[tokio::test]
async fn load_manifest_defaults_on_corrupt_json() {
    let dir = LauncherDirGuard::acquire("modrinth_manifest_corrupt").await;
    let path = dir.project_dir("Test").join("modrinth.json");
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&path, "{ not json").await.unwrap();

    let manifest = load_manifest(&path)
        .await
        .expect("битый json — пустой манифест после бэкапа");
    assert!(manifest.mods.is_empty());

    let backup = path.with_extension("json.bak");
    assert!(
        backup.exists(),
        "битый манифест должен уводиться в .bak перед сбросом"
    );
    assert_eq!(
        std::fs::read_to_string(&backup).expect("содержимое бэкапа"),
        "{ not json",
        "в бэкапе сохраняется исходное содержимое"
    );
}

#[tokio::test]
async fn sync_does_not_requery_known_duplicate_hashes() {
    let mut env = ModrinthEnv::acquire("modrinth_sync_dup_no_requery").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    let batch_mock = mock_foreign_version_files(
            &mut env,
            json!({"hash-f": {"id": "verF1", "project_id": "A", "name": "Dup", "version_number": "9.9.9", "version_type": "release", "dependencies": [], "files": []}}),
            1,
        )
        .await;

    let local_hashes: HashMap<String, String> = HashMap::from([
        ("A.jar".to_string(), "hash-a".to_string()),
        ("Other.jar".to_string(), "hash-f".to_string()),
    ]);

    let manifest = sync_installed_from_hashes(&ctx, local_hashes.clone())
        .await
        .expect("первая синхронизация");
    assert_eq!(
        manifest.mods.len(),
        1,
        "дубликат по проекту не усыновляется, но запоминается"
    );

    let manifest = sync_installed_from_hashes(&ctx, local_hashes)
        .await
        .expect("повторная синхронизация");
    assert_eq!(manifest.mods.len(), 1);
    assert!(
        manifest.known_hashes.contains(&"hash-f".to_string()),
        "хеш дубликата фиксируется в манифесте: {:?}",
        manifest.known_hashes
    );

    batch_mock.assert_async().await;
}

#[tokio::test]
async fn sync_installed_drops_missing_files_and_adopts_foreign_mods() {
    let (mut env, ctx) = seeded_env(
        "modrinth_sync_adopt",
        vec![
            ("A", manifest_entry("A", "hash-a", "verA1", "1.0.0")),
            ("B", manifest_entry("B", "hash-b", "verB1", "2.0.0")),
        ],
    )
    .await;

    mock_foreign_version_files(
            &mut env,
            json!({"hash-f": {"id": "verF1", "project_id": "F", "name": "Foreign", "version_number": "0.5.0", "version_type": "release", "dependencies": [], "files": []}}),
            1,
        )
        .await;
    env.server
        .mock("GET", "/v2/projects")
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body(json!([{"id": "F", "project_type": "mod", "title": "Foreign Mod"}]).to_string())
        .create_async()
        .await;

    let local_hashes: HashMap<String, String> = HashMap::from([
        ("A.jar".to_string(), "hash-a".to_string()),
        ("Foreign.jar".to_string(), "hash-f".to_string()),
    ]);

    let manifest = sync_installed_from_hashes(&ctx, local_hashes)
        .await
        .expect("синхронизация манифеста по хешам");

    assert!(manifest.mods.contains_key("A"));
    assert!(
        !manifest.mods.contains_key("B"),
        "запись без файла в mods должна удаляться из манифеста"
    );
    let foreign = manifest.mods.get("F").expect("foreign-мод усыновляется");
    assert_eq!(foreign.filename, "Foreign.jar");
    assert_eq!(foreign.title, "Foreign Mod");
    assert_eq!(foreign.sha1, "hash-f");
    assert_eq!(foreign.version_number, "0.5.0");

    let saved = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение сохранённого манифеста");
    assert_eq!(
        saved.mods.len(),
        2,
        "результат синхронизации должен сохраняться на диск"
    );
    assert!(saved.mods.contains_key("F"));
}

#[tokio::test]
async fn sync_installed_falls_back_to_version_name_when_projects_fail() {
    let mut env = ModrinthEnv::acquire("modrinth_sync_fallback").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(&ctx, vec![]).await;

    mock_foreign_version_files(
            &mut env,
            json!({"hash-f": {"id": "verF1", "project_id": "F", "name": "Foreign jar", "version_number": "0.5.0", "version_type": "release", "dependencies": [], "files": []}}),
            1,
        )
        .await;
    env.server
        .mock("GET", "/v2/projects")
        .match_query(Matcher::Any)
        .with_status(429)
        .with_header("Retry-After", "0")
        .create_async()
        .await;

    let manifest = sync_installed_from_hashes(
        &ctx,
        HashMap::from([("Foreign.jar".to_string(), "hash-f".to_string())]),
    )
    .await
    .expect("синхронизация");

    let foreign = manifest.mods.get("F").expect("мод усыновляется");
    assert_eq!(
        foreign.title, "Foreign jar",
        "без данных проекта используется имя версии"
    );
}

#[tokio::test]
async fn sync_installed_keeps_manifest_when_hash_lookup_fails() {
    let (mut env, ctx) = seeded_env(
        "modrinth_sync_lookup_fail",
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    env.server
        .mock("POST", "/v2/version_files")
        .with_status(429)
        .with_header("Retry-After", "0")
        .create_async()
        .await;

    let manifest = sync_installed_from_hashes(
        &ctx,
        HashMap::from([
            ("A.jar".to_string(), "hash-a".to_string()),
            ("Foreign.jar".to_string(), "hash-f".to_string()),
        ]),
    )
    .await
    .expect("сбой определения foreign-модов не должен ронять синхронизацию");

    assert!(
        manifest.mods.contains_key("A"),
        "существующая запись остаётся"
    );
    assert!(
        !manifest.mods.contains_key("F"),
        "неопознанный foreign-мод не усыновляется"
    );
}

#[tokio::test]
async fn sync_installed_skips_foreign_mod_with_known_project() {
    let (mut env, ctx) = seeded_env(
        "modrinth_sync_known_project",
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    mock_foreign_version_files(
            &mut env,
            json!({"hash-f": {"id": "verF1", "project_id": "A", "name": "Dup", "version_number": "9.9.9", "version_type": "release", "dependencies": [], "files": []}}),
            1,
        )
        .await;

    let manifest = sync_installed_from_hashes(
        &ctx,
        HashMap::from([
            ("A.jar".to_string(), "hash-a".to_string()),
            ("Other.jar".to_string(), "hash-f".to_string()),
        ]),
    )
    .await
    .expect("синхронизация");

    assert_eq!(manifest.mods.len(), 1, "проект A уже в манифесте");
    let entry = manifest.mods.get("A").expect("запись A");
    assert_eq!(entry.version_number, "1.0.0");
    assert_eq!(
        entry.filename, "A.jar",
        "существующая запись не должна перетираться foreign-версией"
    );
}

#[tokio::test]
async fn sync_drops_entry_when_file_content_diverges_from_manifest() {
    let env = ModrinthEnv::acquire("modrinth_sync_content_diverged").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![(
            "A",
            manifest_entry("A", &sha1_hex(b"expected jar"), "verA1", "1.0.0"),
        )],
    )
    .await;
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();
    tokio::fs::write(ctx.mods_dir.join("A.jar"), b"replaced by user")
        .await
        .unwrap();

    let manifest = sync_installed_from_scan(&ctx)
        .await
        .expect("синхронизация при разошедшемся содержимом");

    assert!(
        !manifest.mods.contains_key("A"),
        "запись, чей sha1 не совпадает с файлом на диске, не должна оставаться"
    );
    let saved = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение сохранённого манифеста");
    assert!(saved.mods.is_empty());
}

#[tokio::test]
async fn sync_cancels_without_save_when_mods_dir_unreadable() {
    let env = ModrinthEnv::acquire("modrinth_sync_unreadable").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;
    tokio::fs::write(&ctx.mods_dir, b"not a directory")
        .await
        .unwrap();

    let result = sync_installed_from_scan(&ctx).await;
    assert!(
        result.is_err(),
        "ошибка чтения mods (не «папки нет») должна отменять синхронизацию"
    );

    let manifest = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(
        manifest.mods.contains_key("A"),
        "манифест не должен сохраняться при ошибке чтения папки модов"
    );
}

#[tokio::test]
async fn sync_waiting_on_manifest_lock_keeps_mod_installed_during_wait() {
    let env = ModrinthEnv::acquire("modrinth_sync_lock_race").await;
    let ctx = env.install_ctx();
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();

    let jar_b = b"mod b jar".to_vec();
    tokio::fs::write(ctx.mods_dir.join("B.jar"), &jar_b)
        .await
        .unwrap();
    seed_mod_manifest(
        &ctx,
        vec![(
            "B",
            manifest_entry("B", &sha1_hex(&jar_b), "verB1", "2.0.0"),
        )],
    )
    .await;

    let lock_guard = MANIFEST_WRITE_LOCK.lock().await;
    let sync_ctx = env.install_ctx();
    let sync_handle = tokio::spawn(async move { sync_installed_from_scan(&sync_ctx).await });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    let jar_a = b"mod a jar".to_vec();
    tokio::fs::write(ctx.mods_dir.join("A.jar"), &jar_a)
        .await
        .unwrap();
    let mut manifest = load_manifest(&ctx.manifest_path).await.unwrap();
    manifest.mods.insert(
        "A".to_string(),
        manifest_entry("A", &sha1_hex(&jar_a), "verA1", "1.0.0"),
    );
    save_manifest(&ctx.manifest_path, &manifest).await.unwrap();

    drop(lock_guard);
    let result = sync_handle.await.unwrap().expect("синхронизация");

    assert!(
        result.mods.contains_key("A"),
        "мод, установленный пока sync ждал лок, не должен выпадать из манифеста"
    );
    assert!(result.mods.contains_key("B"));
    let saved = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert!(saved.mods.contains_key("A"));
    assert!(saved.mods.contains_key("B"));
}

#[tokio::test]
async fn sync_prunes_known_hashes_without_files() {
    let env = ModrinthEnv::acquire("modrinth_prune_known").await;
    let ctx = env.install_ctx();
    tokio::fs::create_dir_all(&ctx.mods_dir).await.unwrap();

    let jar_a = b"mod a jar".to_vec();
    tokio::fs::write(ctx.mods_dir.join("A.jar"), &jar_a)
        .await
        .unwrap();
    let manifest = ModrinthManifest {
        mods: [(
            "A".to_string(),
            manifest_entry("A", &sha1_hex(&jar_a), "verA1", "1.0.0"),
        )]
        .into_iter()
        .collect(),
        known_hashes: vec![sha1_hex(&jar_a), "hash-gone".to_string()],
    };
    save_manifest(&ctx.manifest_path, &manifest).await.unwrap();

    let synced = sync_installed_from_scan(&ctx)
        .await
        .expect("синхронизация с пруном");

    assert_eq!(
        synced.known_hashes,
        vec![sha1_hex(&jar_a)],
        "хеши без файла в mods не должны накапливаться"
    );
    let saved = load_manifest(&ctx.manifest_path)
        .await
        .expect("чтение манифеста");
    assert_eq!(saved.known_hashes, vec![sha1_hex(&jar_a)]);
}

#[tokio::test]
async fn update_manifest_returns_default_for_missing_file() {
    let env = ModrinthEnv::acquire("modrinth_update_manifest_missing").await;
    let ctx = env.install_ctx();

    let mods_len = update_manifest(&ctx, async |manifest| Ok(manifest.mods.len()))
        .await
        .expect("update_manifest на отсутствующем манифесте");

    assert_eq!(mods_len, 0);
}

#[tokio::test]
async fn update_manifest_reads_existing_manifest_under_lock() {
    let env = ModrinthEnv::acquire("modrinth_update_manifest_existing").await;
    let ctx = env.install_ctx();
    seed_mod_manifest(
        &ctx,
        vec![("A", manifest_entry("A", "hash-a", "verA1", "1.0.0"))],
    )
    .await;

    let found = update_manifest(&ctx, async |manifest| Ok(manifest.mods.contains_key("A")))
        .await
        .expect("update_manifest на существующем манифесте");

    assert!(found);
}

#[tokio::test]
async fn update_manifest_propagates_closure_error() {
    let env = ModrinthEnv::acquire("modrinth_update_manifest_error").await;
    let ctx = env.install_ctx();

    let error = update_manifest(&ctx, async |manifest| {
        manifest.mods.clear();
        Err::<(), _>(anyhow::anyhow!("сбой обновления манифеста"))
    })
    .await
    .expect_err("ошибка замыкания должна пробрасываться");

    assert_eq!(error.to_string(), "сбой обновления манифеста");
    assert!(
        !ctx.manifest_path.exists(),
        "ошибка замыкания не должна сохранять манифест"
    );
}

#[tokio::test]
async fn update_manifest_waits_for_write_lock() {
    let env = ModrinthEnv::acquire("modrinth_update_manifest_lock").await;
    let ctx = env.install_ctx();
    let lock_guard = MANIFEST_WRITE_LOCK.lock().await;
    let handle = tokio::spawn(async move {
        update_manifest(&ctx, async |manifest| Ok(manifest.mods.len())).await
    });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(
        !handle.is_finished(),
        "update_manifest должен ждать MANIFEST_WRITE_LOCK"
    );
    drop(lock_guard);
    handle
        .await
        .expect("задача update_manifest")
        .expect("update_manifest после освобождения лока");
}

#[cfg(all(test, unix))]
mod collect_installed_hashes_tests {
    use super::collect_installed_hashes;
    use crate::test_support::LauncherDirGuard;

    #[tokio::test]
    async fn collect_installed_hashes_skips_entries_with_read_error() {
        let guard = LauncherDirGuard::acquire("modrinth_installed_scan").await;
        let mods_dir = guard.project_dir("Proj").join("mods");
        tokio::fs::create_dir_all(&mods_dir)
            .await
            .expect("создание папки модов");
        tokio::fs::write(mods_dir.join("good.jar"), b"jar-content")
            .await
            .expect("запись мода");

        let unreadable = mods_dir.join("broken.jar");
        tokio::fs::write(&unreadable, b"broken")
            .await
            .expect("запись проблемного мода");
        deny_read_permission(&unreadable);

        let hashes = collect_installed_hashes(&mods_dir)
            .await
            .expect("скан папки модов");
        assert_eq!(
            hashes.len(),
            1,
            "скан должен продолжиться после ошибки чтения"
        );
        assert!(hashes.contains_key("good.jar"));
    }

    fn deny_read_permission(path: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;

        let mut permissions = std::fs::metadata(path)
            .expect("метаданные проблемного мода")
            .permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(path, permissions).expect("права на проблемный мод");
    }
}
