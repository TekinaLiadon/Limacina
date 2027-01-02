use super::{
    clear_pending_after_install, clear_pending_options, get_game_options_inner,
    import_global_game_options_inner, install_options_for_project, read_pending_options,
    save_game_options_inner, save_global_game_options_inner, write_options_file,
    write_pending_options, GameOptions, GLOBAL_OPTIONS_FILE, SETTINGS_DIR_NAME,
};
use crate::commands::game_options::install_game_options;
use crate::test_support::{part_files_in, write_test_zip, LauncherDirGuard, TempDir};

#[tokio::test]
async fn global_options_save_then_import_roundtrip() {
    let guard = LauncherDirGuard::acquire("game_options_global_roundtrip").await;
    let options = GameOptions {
        fov: 105.0,
        ..GameOptions::default()
    };

    save_global_game_options_inner(&options)
        .await
        .expect("сохранение общих настроек");

    let path = guard
        .root()
        .join(SETTINGS_DIR_NAME)
        .join(GLOBAL_OPTIONS_FILE);
    assert!(
        path.exists(),
        "файл общих настроек должен создаваться: {}",
        path.display()
    );

    let imported = import_global_game_options_inner()
        .await
        .expect("чтение общих настроек")
        .expect("сохранённый файл должен импортироваться");
    assert_eq!(
        imported, options,
        "импорт должен возвращать сохранённые настройки"
    );
}

#[tokio::test]
async fn global_options_import_without_file_returns_none() {
    let _guard = LauncherDirGuard::acquire("game_options_global_missing").await;

    let imported = import_global_game_options_inner()
        .await
        .expect("чтение общих настроек без файла");

    assert!(
        imported.is_none(),
        "без файла импорт должен возвращать None"
    );
}

#[tokio::test]
async fn global_options_import_rejects_corrupt_file() {
    let guard = LauncherDirGuard::acquire("game_options_global_corrupt").await;
    let dir = guard.root().join(SETTINGS_DIR_NAME);
    std::fs::create_dir_all(&dir).expect("создание каталога настроек");
    std::fs::write(dir.join(GLOBAL_OPTIONS_FILE), "{ сломанный json").expect("запись битого файла");

    let error = import_global_game_options_inner()
        .await
        .expect_err("битый файл общих настроек должен отклоняться");

    assert!(
        error
            .to_string()
            .contains("Повреждён файл общих настроек игры"),
        "ошибка должна объяснять проблему: {error}"
    );
}

#[tokio::test]
async fn write_options_file_replaces_content_without_part() {
    let guard = LauncherDirGuard::acquire("game_options_atomic").await;
    let path = guard
        .root()
        .join("project")
        .join("Proj")
        .join("options.txt");

    write_options_file(&path, "fov:70\n")
        .await
        .expect("запись options.txt");
    assert_eq!(tokio::fs::read_to_string(&path).await.unwrap(), "fov:70\n");

    let part = path.with_extension("txt.part");
    tokio::fs::write(&part, "garbage")
        .await
        .expect("симуляция обрыва прошлой записи");

    write_options_file(&path, "fov:90\n")
        .await
        .expect("повторная запись options.txt");
    assert_eq!(tokio::fs::read_to_string(&path).await.unwrap(), "fov:90\n");
    assert_eq!(
        part_files_in(path.parent().expect("родительская директория")),
        vec![part],
        "успешная запись не должна оставлять своих .part — чужой убирает стартовая чистка"
    );
}

#[tokio::test]
async fn get_game_options_rejects_empty_project_name() {
    let _guard = LauncherDirGuard::acquire("game_options_empty").await;

    let result = get_game_options_inner("").await;

    assert!(
        result.is_err(),
        "пустое имя проекта не должно читать options.txt из корня лаунчера"
    );
}

#[tokio::test]
async fn get_game_options_rejects_unsafe_project_name() {
    let _guard = LauncherDirGuard::acquire("game_options_unsafe").await;

    for name in ["../evil", "/abs", "C:\\evil", "a/../b"] {
        assert!(
            get_game_options_inner(name).await.is_err(),
            "имя {name:?} должно отклоняться"
        );
    }
}

#[tokio::test]
async fn save_game_options_rejects_unsafe_project_name() {
    let guard = LauncherDirGuard::acquire("game_options_save_unsafe").await;

    let result = save_game_options_inner("../evil", &super::GameOptions::default()).await;

    assert!(result.is_err(), "имя с обходом пути должно отклоняться");
    assert!(
        !guard.root().join("evil").exists(),
        "запись не должна выходить за пределы папки проекта"
    );
}

#[tokio::test]
async fn get_game_options_allows_legitimate_name() {
    let _guard = LauncherDirGuard::acquire("game_options_legit").await;

    let data = get_game_options_inner("LegitProj")
        .await
        .expect("легитимное имя проекта должно работать");

    assert!(!data.version_ready);
    assert!(data.available_resource_packs.is_empty());
}

#[tokio::test]
async fn resource_packs_include_directories_with_pack_mcmeta() {
    let guard = LauncherDirGuard::acquire("game_options_pack_dirs").await;
    let packs_dir = guard.project_dir("Cordelia").join("resourcepacks");
    std::fs::create_dir_all(packs_dir.join("folder-pack")).unwrap();
    std::fs::write(packs_dir.join("folder-pack/pack.mcmeta"), b"{}").unwrap();
    std::fs::create_dir_all(packs_dir.join("empty-dir")).unwrap();
    std::fs::write(packs_dir.join("zipped.zip"), b"PK").unwrap();

    let data = get_game_options_inner("Cordelia")
        .await
        .expect("список ресурс-паков");

    assert_eq!(
        data.available_resource_packs,
        vec![
            "file/folder-pack".to_string(),
            "file/zipped.zip".to_string(),
        ],
        "пак отдаётся в формате игры, папка без pack.mcmeta в список не попадает"
    );
}

#[test]
fn normalize_resource_packs_moves_legacy_names_to_game_format() {
    let available = vec![
        "file/Faithful.zip".to_string(),
        "file/folder-pack".to_string(),
    ];
    let mut packs = vec![
        "Faithful.zip".to_string(),
        "folder-pack".to_string(),
        "file/AlreadyOk.zip".to_string(),
        "mod_resources".to_string(),
        "server/remote".to_string(),
    ];

    super::normalize_resource_packs(&mut packs, &available);

    assert_eq!(
        packs,
        vec![
            "file/Faithful.zip".to_string(),
            "file/folder-pack".to_string(),
            "file/AlreadyOk.zip".to_string(),
            "mod_resources".to_string(),
            "server/remote".to_string(),
        ],
        "легаси-имена локальных паков получают префикс, чужие идентификаторы не трогаются"
    );
}

#[tokio::test]
async fn install_game_options_creates_file_with_version_and_settings() {
    let dir = TempDir::new("install_options_create");
    write_test_zip(
        &dir.0.join("1.16.5.jar"),
        &[("version.json", br#"{"world_version":2586}"#)],
    );
    let options = super::GameOptions {
        render_distance: 8,
        ..super::GameOptions::default()
    };

    install_game_options(&dir.0, "1.16.5", Some(&options))
        .await
        .expect("создание options.txt при установке");

    let created = std::fs::read_to_string(dir.0.join(super::OPTIONS_FILE)).unwrap();
    assert_eq!(created.lines().next(), Some("version:2586"));
    assert!(
        created.contains("renderDistance:8"),
        "настройки с фронта попадают в файл: {created}"
    );
    assert!(
        created.contains("narrator:0"),
        "нарратор выключается вместе с настройками: {created}"
    );
    assert!(
        created.contains("onboardAccessibility:false"),
        "приветственный экран нарратора не показывается: {created}"
    );
}

#[tokio::test]
async fn install_game_options_repairs_version_and_keeps_foreign_keys() {
    let dir = TempDir::new("install_options_repair");
    write_test_zip(
        &dir.0.join("1.16.5.jar"),
        &[("version.json", br#"{"world_version":2586}"#)],
    );
    std::fs::write(
        dir.0.join(super::OPTIONS_FILE),
        "version:1.16.5\nmouseSensitivity:0.5\nnarrator:1\nfov:0.5\n",
    )
    .unwrap();

    install_game_options(&dir.0, "1.16.5", None)
        .await
        .expect("выравнивание options.txt при установке");

    let repaired = std::fs::read_to_string(dir.0.join(super::OPTIONS_FILE)).unwrap();
    assert_eq!(repaired.lines().next(), Some("version:2586"));
    assert!(repaired.contains("mouseSensitivity:0.5"));
    assert!(repaired.contains("fov:0.5"));
    assert!(
        repaired.contains("narrator:0"),
        "включённый нарратор выключается: {repaired}"
    );
    assert!(
        repaired.contains("onboardAccessibility:false"),
        "приветственный экран нарратора не показывается: {repaired}"
    );
    assert!(
        !repaired.contains("renderDistance"),
        "без настроек с фронта чужие ключи не дозаписываются"
    );
}

#[tokio::test]
async fn install_game_options_skips_without_client_jar() {
    let dir = TempDir::new("install_options_no_jar");

    install_game_options(&dir.0, "1.16.5", Some(&super::GameOptions::default()))
        .await
        .expect("отсутствие jar не ломает установку");

    assert!(
        !dir.0.join(super::OPTIONS_FILE).exists(),
        "без data version файл не создаётся"
    );
}

#[tokio::test]
async fn save_game_options_writes_pending_when_file_is_missing() {
    let guard = LauncherDirGuard::acquire("game_options_pending_save").await;
    let options = super::GameOptions {
        fov: 90.0,
        ..super::GameOptions::default()
    };

    save_game_options_inner("Cordelia", &options)
        .await
        .expect("сохранение до установки уходит в отложенное хранилище");

    assert!(
        !guard
            .project_dir("Cordelia")
            .join(super::OPTIONS_FILE)
            .exists(),
        "options.txt без валидного version не создаётся"
    );
    let pending = read_pending_options("Cordelia")
        .await
        .expect("чтение отложенных настроек")
        .expect("отложенные настройки записаны на диск");
    assert_eq!(pending.fov, 90.0);
}

#[tokio::test]
async fn save_game_options_writes_pending_when_version_is_broken() {
    let guard = LauncherDirGuard::acquire("game_options_pending_broken").await;
    let path = guard.project_dir("Cordelia").join(super::OPTIONS_FILE);
    std::fs::create_dir_all(path.parent().expect("папка проекта")).unwrap();
    std::fs::write(&path, "version:1.16.5\nfov:0.5\n").unwrap();

    save_game_options_inner("Cordelia", &super::GameOptions::default())
        .await
        .expect("настройки уходят в отложенное хранилище");

    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "version:1.16.5\nfov:0.5\n",
        "файл без валидного version не изменяется"
    );
    assert!(
        read_pending_options("Cordelia")
            .await
            .expect("чтение отложенных настроек")
            .is_some(),
        "отложенные настройки записаны на диск"
    );
}

#[tokio::test]
async fn get_game_options_returns_pending_when_version_is_not_ready() {
    let _guard = LauncherDirGuard::acquire("game_options_pending_load").await;
    let options = super::GameOptions {
        render_distance: 16,
        ..super::GameOptions::default()
    };
    save_game_options_inner("Cordelia", &options)
        .await
        .expect("запись отложенных настроек");

    let data = get_game_options_inner("Cordelia")
        .await
        .expect("загрузка настроек");

    assert!(!data.version_ready);
    assert_eq!(
        data.options.render_distance, 16,
        "отложенные настройки возвращаются вместо пустого файла"
    );
}

#[tokio::test]
async fn get_game_options_prefers_file_when_version_is_ready() {
    let guard = LauncherDirGuard::acquire("game_options_pending_stale").await;
    let project_dir = guard.project_dir("Cordelia");
    std::fs::create_dir_all(&project_dir).unwrap();
    std::fs::write(
        project_dir.join(super::OPTIONS_FILE),
        "version:2586\nfov:0.5\n",
    )
    .unwrap();
    let stale = super::GameOptions {
        fov: 110.0,
        ..super::GameOptions::default()
    };
    write_pending_options("Cordelia", &stale)
        .await
        .expect("запись устаревших отложенных настроек");

    let data = get_game_options_inner("Cordelia")
        .await
        .expect("загрузка настроек");

    assert!(data.version_ready);
    assert_eq!(
        data.options.fov, 90.0,
        "настройки из файла побеждают устаревший pending"
    );
}

#[tokio::test]
async fn read_pending_options_ignores_corrupt_file() {
    let guard = LauncherDirGuard::acquire("game_options_pending_corrupt").await;
    let project_dir = guard.project_dir("Cordelia");
    std::fs::create_dir_all(&project_dir).unwrap();
    std::fs::write(project_dir.join(super::PENDING_OPTIONS_FILE), "{ broken").unwrap();

    let pending = read_pending_options("Cordelia")
        .await
        .expect("повреждённый файл не ломает чтение");

    assert!(
        pending.is_none(),
        "повреждённый кэш трактуется как отсутствие"
    );
}

#[tokio::test]
async fn clear_pending_options_removes_file_and_tolerates_missing() {
    let _guard = LauncherDirGuard::acquire("game_options_pending_clear").await;
    write_pending_options("Cordelia", &super::GameOptions::default())
        .await
        .expect("запись отложенных настроек");

    clear_pending_options("Cordelia")
        .await
        .expect("удаление отложенных настроек");
    assert!(read_pending_options("Cordelia")
        .await
        .expect("чтение после удаления")
        .is_none());

    clear_pending_options("Cordelia")
        .await
        .expect("повторное удаление без файла не даёт ошибку");
}

#[tokio::test]
async fn install_options_for_project_prefers_explicit_options() {
    let _guard = LauncherDirGuard::acquire("game_options_install_explicit").await;
    let pending = super::GameOptions {
        fov: 110.0,
        ..super::GameOptions::default()
    };
    write_pending_options("Cordelia", &pending)
        .await
        .expect("запись отложенных настроек");

    let resolved = install_options_for_project("Cordelia", Some(&super::GameOptions::default()))
        .await
        .expect("выбор настроек установки");

    assert_eq!(
        resolved.expect("настройки переданы").fov,
        70.0,
        "явные настройки с фронта побеждают отложенные"
    );
}

#[tokio::test]
async fn install_options_for_project_falls_back_to_pending() {
    let _guard = LauncherDirGuard::acquire("game_options_install_fallback").await;
    let pending = super::GameOptions {
        render_distance: 16,
        ..super::GameOptions::default()
    };
    write_pending_options("Cordelia", &pending)
        .await
        .expect("запись отложенных настроек");

    let resolved = install_options_for_project("Cordelia", None)
        .await
        .expect("выбор настроек установки");

    assert_eq!(
        resolved
            .expect("отложенные настройки подхвачены")
            .render_distance,
        16,
        "после перезапуска лаунчера отложенные настройки применяются при установке"
    );
}

#[tokio::test]
async fn install_options_for_project_returns_none_without_pending() {
    let _guard = LauncherDirGuard::acquire("game_options_install_none").await;

    let resolved = install_options_for_project("Cordelia", None)
        .await
        .expect("выбор настроек установки");

    assert!(resolved.is_none());
}

#[tokio::test]
async fn clear_pending_after_install_clears_when_file_ready() {
    let guard = LauncherDirGuard::acquire("game_options_clear_ready").await;
    let game_dir = guard.project_dir("Cordelia");
    std::fs::create_dir_all(&game_dir).unwrap();
    std::fs::write(game_dir.join(super::OPTIONS_FILE), "version:2586\n").unwrap();
    write_pending_options("Cordelia", &super::GameOptions::default())
        .await
        .expect("запись отложенных настроек");

    clear_pending_after_install("Cordelia", &game_dir)
        .await
        .expect("очистка после установки");

    assert!(
        read_pending_options("Cordelia")
            .await
            .expect("чтение после установки")
            .is_none(),
        "отложенные настройки уходят после успешной установки"
    );
}

#[tokio::test]
async fn clear_pending_after_install_keeps_pending_without_file() {
    let guard = LauncherDirGuard::acquire("game_options_clear_not_ready").await;
    let game_dir = guard.project_dir("Cordelia");
    std::fs::create_dir_all(&game_dir).unwrap();
    write_pending_options("Cordelia", &super::GameOptions::default())
        .await
        .expect("запись отложенных настроек");

    clear_pending_after_install("Cordelia", &game_dir)
        .await
        .expect("очистка без выровненного файла");

    assert!(
        read_pending_options("Cordelia")
            .await
            .expect("чтение после установки")
            .is_some(),
        "без выровненного файла настройки ждут следующей попытки установки"
    );
}

#[tokio::test]
async fn save_game_options_merges_into_file_created_by_game() {
    let guard = LauncherDirGuard::acquire("game_options_save_ready").await;
    let path = guard.project_dir("Cordelia").join(super::OPTIONS_FILE);
    std::fs::create_dir_all(path.parent().expect("папка проекта")).unwrap();
    std::fs::write(&path, "version:2586\nmouseSensitivity:0.5\n").unwrap();

    save_game_options_inner("Cordelia", &super::GameOptions::default())
        .await
        .expect("сохранение настроек в выровненный файл");

    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        saved.contains("version:2586"),
        "version сохраняется: {saved}"
    );
    assert!(
        saved.contains("mouseSensitivity:0.5"),
        "чужие ключи не трогаются: {saved}"
    );
    assert!(
        saved.contains("renderDistance:12"),
        "настройки лаунчера записаны: {saved}"
    );
}
