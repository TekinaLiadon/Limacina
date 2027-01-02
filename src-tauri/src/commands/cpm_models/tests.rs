use super::*;
use crate::test_support::{online_global_state, LauncherDirGuard, MockEnv};
use crate::utils::ipc_headers::decode_percent_header;
use tauri::http::{HeaderMap, HeaderValue};

#[test]
fn extract_cpm_project_path_finds_associated_file() {
    let args = vec![
        "--flag".to_string(),
        "C:/models/skin.CPMPROJECT".to_string(),
        "other.txt".to_string(),
    ];
    assert_eq!(
        extract_cpm_project_path(args.into_iter()),
        Some("C:/models/skin.CPMPROJECT".to_string())
    );
    assert_eq!(extract_cpm_project_path(std::iter::empty::<String>()), None);
}

const SYNC_PROJECT: &str = "Cordelia";

fn sync_state(server_url: &str, online: bool, with_session: bool) -> Mutex<GlobalState> {
    let mut state = online_global_state(SYNC_PROJECT, SYNC_PROJECT, server_url, with_session);
    state.get_mut().project_config.online = online;
    state
}

fn online_entry(id: i64, file: &str, url: &str) -> CpmModelEntry {
    CpmModelEntry {
        id: Some(id),
        file: file.to_string(),
        name: file.to_string(),
        url: Some(url.to_string()),
        skin_type: Some(SKIN_TYPE_DEFAULT),
        offline: false,
        format: None,
    }
}

async fn seed_manifest(entries: Vec<CpmModelEntry>) {
    save_manifest(SYNC_PROJECT, &CpmModelManifest { models: entries })
        .await
        .expect("запись стартового манифеста");
}

async fn write_model_file(file: &str, content: &[u8]) {
    let dir = player_models_dir(SYNC_PROJECT).unwrap();
    tokio::fs::create_dir_all(&dir).await.unwrap();
    tokio::fs::write(dir.join(file), content).await.unwrap();
}

async fn model_file_exists(file: &str) -> bool {
    tokio::fs::try_exists(player_models_dir(SYNC_PROJECT).unwrap().join(file))
        .await
        .unwrap()
}

fn models_mock_body(items: &[serde_json::Value]) -> String {
    serde_json::Value::Array(items.to_vec()).to_string()
}

async fn mock_models_endpoint(server: &mut mockito::ServerGuard, body: String) {
    server
        .mock("GET", "/v1/common/content/models/uuid-1")
        .with_status(200)
        .with_body(body)
        .create_async()
        .await;
}

async fn manifest_files(project: &str) -> Vec<String> {
    read_manifest(project)
        .await
        .unwrap()
        .models
        .iter()
        .map(|m| m.file.clone())
        .collect()
}

async fn save_displaced_model() -> Result<()> {
    save_player_model_inner(
        SYNC_PROJECT,
        "new".to_string(),
        Some("https://cdn.example.com/m/7v2".to_string()),
        Some(7),
        None,
        None,
        None,
    )
    .await
}

async fn displaced_model_env() {
    seed_manifest(vec![online_entry(
        7,
        "old.cpmmodel",
        "https://cdn.example.com/m/7",
    )])
    .await;
    write_model_file("old.cpmmodel", b"old").await;
    set_selected_model(SYNC_PROJECT, "old.cpmmodel")
        .await
        .unwrap();
}

#[cfg(unix)]
struct ReadOnlyDir(std::path::PathBuf);

#[cfg(unix)]
impl ReadOnlyDir {
    fn lock(path: std::path::PathBuf) -> Self {
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o500))
            .expect("каталог переводится в read-only");
        Self(path)
    }
}

#[cfg(unix)]
impl Drop for ReadOnlyDir {
    fn drop(&mut self) {
        let _ =
            std::fs::set_permissions(&self.0, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    }
}

#[tokio::test]
async fn sync_player_models_skips_offline_project_without_server_call() {
    let _guard = LauncherDirGuard::acquire("cpm_sync_offline").await;
    let state = sync_state("http://127.0.0.1:1", false, true);

    sync_player_models(&state)
        .await
        .expect("офлайн-профиль пропускается без ошибок");
}

#[tokio::test]
async fn sync_player_models_requires_session_for_online_project() {
    let _guard = LauncherDirGuard::acquire("cpm_sync_no_session").await;
    let state = sync_state("http://127.0.0.1:1", true, false);

    let error = sync_player_models(&state)
        .await
        .expect_err("без сессии синхронизация невозможна");
    assert!(matches!(
        error.downcast_ref::<LauncherError>(),
        Some(LauncherError::NoSession)
    ));
}

#[tokio::test]
async fn corrupt_manifest_is_backed_up_and_save_proceeds() {
    let _guard = LauncherDirGuard::acquire("cpm_manifest_corrupt").await;
    let path = manifest_path(SYNC_PROJECT).unwrap();
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&path, "{ broken").await.unwrap();

    save_player_model_inner(
        SYNC_PROJECT,
        "new".to_string(),
        Some("https://cdn.example.com/m/7v2".to_string()),
        Some(7),
        None,
        None,
        None,
    )
    .await
    .expect("битый манифест не должен блокировать сохранение модели");

    let backup = tokio::fs::read_to_string(path.with_extension("json.bak"))
        .await
        .expect("битый манифест должен быть забэкаплен");
    assert!(backup.contains("broken"), "в бэкапе исходное содержимое");
    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1, "сохранённая модель в манифесте");
    assert_eq!(manifest.models[0].id, Some(7));
}

#[tokio::test]
async fn sync_player_models_adds_server_models_and_selects_newest() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_sync_add").await;
    mock_models_endpoint(
        &mut server,
        models_mock_body(&[serde_json::json!({
            "id": 5,
            "url": "https://cdn.example.com/m/5"
        })]),
    )
    .await;
    let state = sync_state(&server.url(), true, true);

    sync_player_models(&state)
        .await
        .expect("первая синхронизация");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1, "модель с сервера добавлена");
    let added = &manifest.models[0];
    assert_eq!(added.id, Some(5));
    assert_eq!(added.url.as_deref(), Some("https://cdn.example.com/m/5"));
    assert!(
        model_file_exists(&added.file).await,
        "файл-заглушка должен быть записан"
    );

    let selected = read_selected_model(SYNC_PROJECT).await.unwrap();
    assert_eq!(
        selected.as_deref(),
        Some(added.file.as_str()),
        "при первой синхронизации модель выбирается автоматически"
    );
}

#[tokio::test]
async fn sync_player_models_removes_gone_models_and_rebinds_selection() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_sync_remove").await;
    mock_models_endpoint(
        &mut server,
        models_mock_body(&[serde_json::json!({
            "id": 2,
            "url": "https://cdn.example.com/m/2"
        })]),
    )
    .await;
    let state = sync_state(&server.url(), true, true);

    seed_manifest(vec![
        online_entry(1, "gone.cpmmodel", "https://cdn.example.com/m/1"),
        online_entry(2, "stay.cpmmodel", "https://cdn.example.com/m/2"),
    ])
    .await;
    write_model_file("gone.cpmmodel", b"old stub").await;
    write_model_file("stay.cpmmodel", b"stay stub").await;
    set_selected_model(SYNC_PROJECT, "gone.cpmmodel")
        .await
        .unwrap();

    sync_player_models(&state).await.expect("синхронизация");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(
        manifest
            .models
            .iter()
            .map(|m| m.file.as_str())
            .collect::<Vec<_>>(),
        vec!["stay.cpmmodel"],
        "исчезнувшая с сервера модель удаляется из манифеста"
    );
    assert!(
        !model_file_exists("gone.cpmmodel").await,
        "файл исчезнувшей модели должен быть удалён"
    );
    assert!(model_file_exists("stay.cpmmodel").await);
    assert_eq!(
        read_selected_model(SYNC_PROJECT).await.unwrap().as_deref(),
        Some("stay.cpmmodel"),
        "выбор должен переехать на оставшуюся модель"
    );
}

#[tokio::test]
async fn sync_player_models_rewrites_stub_when_url_changes() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_sync_url").await;
    mock_models_endpoint(
        &mut server,
        models_mock_body(&[serde_json::json!({
            "id": 1,
            "url": "https://cdn.example.com/m/new"
        })]),
    )
    .await;
    let state = sync_state(&server.url(), true, true);

    seed_manifest(vec![online_entry(
        1,
        "a.cpmmodel",
        "https://cdn.example.com/m/old",
    )])
    .await;
    write_model_file("a.cpmmodel", b"stub with old url").await;

    sync_player_models(&state).await.expect("синхронизация");

    let stub = tokio::fs::read(player_models_dir(SYNC_PROJECT).unwrap().join("a.cpmmodel"))
        .await
        .unwrap();
    let stub = String::from_utf8_lossy(&stub).into_owned();
    assert!(
        stub.contains("raw:https://cdn.example.com/m/new"),
        "заглушка должна быть перезаписана с новой ссылкой: {stub}"
    );
    assert!(!stub.contains("m/old"), "старая ссылка не должна остаться");
}

#[tokio::test]
async fn sync_player_models_keeps_offline_entries_without_server_id() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_sync_offline_entry").await;
    mock_models_endpoint(&mut server, models_mock_body(&[])).await;
    let state = sync_state(&server.url(), true, true);

    let local = CpmModelEntry {
        id: None,
        file: "local.cpmmodel".to_string(),
        name: "local".to_string(),
        url: None,
        skin_type: None,
        offline: true,
        format: None,
    };
    seed_manifest(vec![local]).await;
    write_model_file("local.cpmmodel", b"local model").await;

    sync_player_models(&state).await.expect("синхронизация");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(
        manifest.models.len(),
        1,
        "локальная модель не подчиняется серверному списку"
    );
    assert!(model_file_exists("local.cpmmodel").await);
    assert!(
        read_selected_model(SYNC_PROJECT).await.unwrap().is_none(),
        "без добавленных моделей выбор не навязывается"
    );
}

#[tokio::test]
async fn sync_player_models_propagates_server_errors() {
    let _guard = LauncherDirGuard::acquire("cpm_sync_error").await;
    let state = sync_state("http://127.0.0.1:1", true, true);

    assert!(
        sync_player_models(&state).await.is_err(),
        "недоступный сервер должен дать ошибку синхронизации"
    );
}

#[tokio::test]
async fn save_player_model_swaps_file_and_removes_previous_jar() {
    let _guard = LauncherDirGuard::acquire("cpm_replace_swap").await;
    seed_manifest(vec![
        online_entry(7, "old.cpmmodel", "https://cdn.example.com/m/7"),
        online_entry(8, "keep.cpmmodel", "https://cdn.example.com/m/8"),
    ])
    .await;
    write_model_file("old.cpmmodel", b"old").await;
    write_model_file("keep.cpmmodel", b"keep").await;

    save_player_model_inner(
        SYNC_PROJECT,
        "new".to_string(),
        Some("https://cdn.example.com/m/7v2".to_string()),
        Some(7),
        None,
        None,
        None,
    )
    .await
    .expect("замена записи");

    assert_eq!(
        manifest_files(SYNC_PROJECT).await,
        vec!["keep.cpmmodel", "limacina_7_new.cpmmodel"]
    );
    assert!(
        !model_file_exists("old.cpmmodel").await,
        "файл предыдущей версии должен быть удалён"
    );
    assert!(model_file_exists("keep.cpmmodel").await);
    assert!(model_file_exists("limacina_7_new.cpmmodel").await);
    assert_eq!(
        read_selected_model(SYNC_PROJECT).await.unwrap().as_deref(),
        Some("limacina_7_new.cpmmodel"),
        "сохранённая модель выбирается в игре"
    );
}

#[tokio::test]
async fn save_player_model_keeps_file_when_reuploading_same_model() {
    let _guard = LauncherDirGuard::acquire("cpm_replace_same").await;

    save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        Some("https://cdn.example.com/m/9".to_string()),
        Some(9),
        None,
        None,
        None,
    )
    .await
    .expect("первая загрузка");

    save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        Some("https://cdn.example.com/m/9v2".to_string()),
        Some(9),
        None,
        None,
        None,
    )
    .await
    .expect("повторная загрузка");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1);
    assert_eq!(
        manifest.models[0].url.as_deref(),
        Some("https://cdn.example.com/m/9v2")
    );
    assert!(
        model_file_exists("limacina_9_Hero.cpmmodel").await,
        "переименования не было — файл не должен удаляться"
    );
}

#[tokio::test]
async fn save_player_model_rejects_oversized_offline_data() {
    let _guard = LauncherDirGuard::acquire("cpm_save_limit").await;
    let data = vec![0u8; (CPM_PROJECT_MAX_BYTES + 1024) as usize];

    let error = save_player_model_inner(
        SYNC_PROJECT,
        "Big".to_string(),
        None,
        None,
        None,
        Some(data),
        None,
    )
    .await
    .expect_err("офлайн-данные больше лимита должны быть отклонены");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ошибка лимита должна быть InvalidInput: {error}"
    );
    assert!(
        error.to_string().contains("слишком большие"),
        "русская ошибка лимита: {error}"
    );
}

#[tokio::test]
async fn save_player_model_write_failure_leaves_no_dangling_state() {
    let _guard = LauncherDirGuard::acquire("cpm_save_write_fail").await;
    let file = local_model_file_name("Hero");
    let dir = player_models_dir(SYNC_PROJECT).unwrap();
    tokio::fs::create_dir_all(dir.join(&file)).await.unwrap();

    let error = save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        None,
        None,
        None,
        Some(b"model".to_vec()),
        None,
    )
    .await
    .expect_err("сбой записи файла модели");

    assert!(
        !error.to_string().is_empty(),
        "ошибка записи должна вернуться вызывающему"
    );
    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert!(
        manifest.models.is_empty(),
        "манифест не должен ссылаться на незаписанный файл"
    );
    assert_eq!(
        read_selected_model(SYNC_PROJECT).await.unwrap(),
        None,
        "выбор не должен указывать на несуществующий файл"
    );
}

#[tokio::test]
async fn save_player_model_retry_after_failure_restores_offline_state() {
    let _guard = LauncherDirGuard::acquire("cpm_save_retry").await;
    let file = local_model_file_name("Hero");
    let dir = player_models_dir(SYNC_PROJECT).unwrap();
    tokio::fs::create_dir_all(dir.join(&file)).await.unwrap();

    save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        None,
        None,
        None,
        Some(b"model".to_vec()),
        None,
    )
    .await
    .expect_err("первое сохранение падает на записи файла");

    tokio::fs::remove_dir_all(dir.join(&file)).await.unwrap();

    save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        None,
        None,
        None,
        Some(b"model v2".to_vec()),
        None,
    )
    .await
    .expect("повторное сохранение чинит состояние");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1);
    assert_eq!(manifest.models[0].file, file);
    assert!(model_file_exists(&file).await);
    assert_eq!(
        read_selected_model(SYNC_PROJECT).await.unwrap().as_deref(),
        Some(file.as_str()),
        "после повтора выбор указывает на существующий файл"
    );
}

#[tokio::test]
async fn save_player_model_writes_bbmodel_format() {
    let _guard = LauncherDirGuard::acquire("cpm_save_bbmodel").await;

    save_player_model_inner(
        SYNC_PROJECT,
        "Blockbench".to_string(),
        None,
        None,
        None,
        Some(b"model".to_vec()),
        Some(ModelFormat::Bbmodel),
    )
    .await
    .expect("сохранение bbmodel-модели");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1);
    assert_eq!(manifest.models[0].format, Some(ModelFormat::Bbmodel));
}

#[tokio::test]
async fn save_player_model_without_format_writes_cpm() {
    let _guard = LauncherDirGuard::acquire("cpm_save_default_format").await;

    save_player_model_inner(
        SYNC_PROJECT,
        "Plain".to_string(),
        Some("https://cdn.example.com/m/3".to_string()),
        Some(3),
        None,
        None,
        None,
    )
    .await
    .expect("сохранение без формата");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models[0].format, Some(ModelFormat::Cpm));
}

#[tokio::test]
async fn save_player_model_reupload_keeps_passed_format() {
    let _guard = LauncherDirGuard::acquire("cpm_save_format_stable").await;

    save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        Some("https://cdn.example.com/m/11".to_string()),
        Some(11),
        None,
        None,
        Some(ModelFormat::Bbmodel),
    )
    .await
    .expect("первая загрузка");

    save_player_model_inner(
        SYNC_PROJECT,
        "Hero".to_string(),
        Some("https://cdn.example.com/m/11v2".to_string()),
        Some(11),
        None,
        None,
        Some(ModelFormat::Bbmodel),
    )
    .await
    .expect("повторная загрузка");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1);
    assert_eq!(
        manifest.models[0].format,
        Some(ModelFormat::Bbmodel),
        "повторная отправка той же модели не меняет формат"
    );
}

#[tokio::test]
async fn sync_player_models_marks_server_entries_as_cpm() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_sync_format").await;
    mock_models_endpoint(
        &mut server,
        models_mock_body(&[serde_json::json!({
            "id": 6,
            "url": "https://cdn.example.com/m/6"
        })]),
    )
    .await;
    let state = sync_state(&server.url(), true, true);

    sync_player_models(&state).await.expect("синхронизация");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models.len(), 1);
    assert_eq!(
        manifest.models[0].format,
        Some(ModelFormat::Cpm),
        "серверные записи всегда cpm"
    );
}

#[tokio::test]
async fn read_manifest_normalizes_missing_and_unknown_format_to_cpm() {
    let _guard = LauncherDirGuard::acquire("cpm_manifest_legacy_format").await;
    let path = manifest_path(SYNC_PROJECT).unwrap();
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(
            &path,
            r#"{"models":[
                {"id":1,"file":"legacy.cpmmodel","name":"Legacy","url":null,"skin_type":null,"offline":false},
                {"id":2,"file":"future.cpmmodel","name":"Future","url":null,"skin_type":null,"offline":false,"format":"gltf"},
                {"id":3,"file":"bb.cpmmodel","name":"Bb","url":null,"skin_type":null,"offline":false,"format":"bbmodel"}
            ]}"#,
        )
        .await
        .unwrap();

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();

    assert_eq!(manifest.models[0].format, Some(ModelFormat::Cpm));
    assert_eq!(manifest.models[1].format, Some(ModelFormat::Cpm));
    assert_eq!(manifest.models[2].format, Some(ModelFormat::Bbmodel));
}

#[tokio::test]
async fn formats_by_server_id_maps_manifest_entries_by_id() {
    let _guard = LauncherDirGuard::acquire("cpm_formats_by_server_id").await;
    let path = manifest_path(SYNC_PROJECT).unwrap();
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(
            &path,
            r#"{"models":[
                {"id":11,"file":"a.cpmmodel","name":"A","url":"https://cdn/11","skin_type":1,"offline":false,"format":"bbmodel"},
                {"id":12,"file":"b.cpmmodel","name":"B","url":"https://cdn/12","skin_type":1,"offline":false},
                {"id":null,"file":"local.cpmmodel","name":"Local","url":null,"skin_type":null,"offline":true,"format":"bbmodel"}
            ]}"#,
        )
        .await
        .unwrap();

    let formats = formats_by_server_id(SYNC_PROJECT).await.unwrap();

    assert_eq!(formats.get(&11), Some(&ModelFormat::Bbmodel));
    assert_eq!(formats.get(&12), Some(&ModelFormat::Cpm));
    assert_eq!(formats.len(), 2, "локальные записи без id не попадают");
}

#[tokio::test]
async fn formats_by_server_id_is_empty_without_manifest() {
    let _guard = LauncherDirGuard::acquire("cpm_formats_missing_manifest").await;

    let formats = formats_by_server_id(SYNC_PROJECT).await.unwrap();

    assert!(formats.is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn save_player_model_failure_at_selection_keeps_previous_selection_valid() {
    let _guard = LauncherDirGuard::acquire("cpm_save_select_fail").await;
    displaced_model_env().await;

    let _read_only = ReadOnlyDir::lock(
        cpm_config_path(SYNC_PROJECT)
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf(),
    );

    let result = save_displaced_model().await;

    result.expect_err("сбой записи cpm.json");
    assert_eq!(
        manifest_files(SYNC_PROJECT).await,
        vec!["limacina_7_new.cpmmodel"],
        "манифест и файл модели коммитятся до выбора"
    );
    assert!(model_file_exists("limacina_7_new.cpmmodel").await);
    assert!(
        model_file_exists("old.cpmmodel").await,
        "вытесненный файл не удаляется до перевеса выбора"
    );
    assert_eq!(
        read_selected_model(SYNC_PROJECT).await.unwrap().as_deref(),
        Some("old.cpmmodel"),
        "старый выбор остаётся валидным"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn save_player_model_keeps_displaced_file_when_manifest_save_fails() {
    let _guard = LauncherDirGuard::acquire("cpm_save_manifest_fail").await;
    displaced_model_env().await;

    let _read_only = ReadOnlyDir::lock(
        manifest_path(SYNC_PROJECT)
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf(),
    );

    let result = save_displaced_model().await;

    result.expect_err("сохранение манифеста должно провалиться");
    assert!(
        model_file_exists("old.cpmmodel").await,
        "вытесненный файл не удаляется при сбое манифеста"
    );
    assert!(
        model_file_exists("limacina_7_new.cpmmodel").await,
        "файл модели записывается до манифеста"
    );
    assert_eq!(
        manifest_files(SYNC_PROJECT).await,
        vec!["old.cpmmodel"],
        "манифест на диске не меняется при сбое записи"
    );
    assert_eq!(
        read_selected_model(SYNC_PROJECT).await.unwrap().as_deref(),
        Some("old.cpmmodel")
    );
}

#[tokio::test]
async fn manifest_survives_concurrent_save_and_sync() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_manifest_race").await;
    let mut items = vec![serde_json::json!({
        "id": 1,
        "url": "https://cdn.example.com/m/1"
    })];
    for id in 100..125 {
        items.push(serde_json::json!({
            "id": id,
            "url": "https://cdn.example.com/m/saved"
        }));
    }
    mock_models_endpoint(&mut server, models_mock_body(&items)).await;
    let state = sync_state(&server.url(), true, true);

    seed_manifest(vec![online_entry(
        1,
        "seed.cpmmodel",
        "https://cdn.example.com/m/1",
    )])
    .await;
    write_model_file("seed.cpmmodel", b"seed").await;

    let save_path = async {
        for i in 0..25u32 {
            save_player_model_inner(
                SYNC_PROJECT,
                format!("saved-{i}"),
                Some("https://cdn.example.com/m/saved".to_string()),
                Some(100 + i64::from(i)),
                None,
                None,
                None,
            )
            .await
            .expect("сохранение модели");
        }
    };
    let sync_path = async {
        for _ in 0..25 {
            sync_player_models(&state).await.expect("синхронизация");
        }
    };
    tokio::join!(save_path, sync_path);

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    for i in 0..25u32 {
        let file = model_file_name(100 + i64::from(i), &format!("saved-{i}"));
        assert!(
            manifest.models.iter().any(|m| m.file == file),
            "запись {file} потеряна при параллельной записи манифеста"
        );
    }
    assert!(
        manifest.models.iter().any(|m| m.id == Some(1)),
        "серверная запись потеряна при параллельной записи манифеста"
    );
}

#[tokio::test]
async fn concurrent_save_and_sync_keeps_the_saved_selection() {
    let MockEnv {
        dir: _dir,
        mut server,
    } = MockEnv::acquire("cpm_save_sync_race").await;
    let mut items = vec![serde_json::json!({
        "id": 1,
        "url": "https://cdn.example.com/m/1"
    })];
    for id in 900..908 {
        items.push(serde_json::json!({
            "id": id,
            "url": "https://cdn.example.com/saved"
        }));
    }
    mock_models_endpoint(&mut server, models_mock_body(&items)).await;
    let state = sync_state(&server.url(), true, true);

    for round in 0..8u32 {
        let id = 900 + i64::from(round);
        let name = format!("Round{round}");
        let (saved, synced) = tokio::join!(
            save_player_model_inner(
                SYNC_PROJECT,
                name.clone(),
                Some("https://cdn.example.com/saved".to_string()),
                Some(id),
                None,
                None,
                None,
            ),
            sync_player_models(&state),
        );
        saved.expect("сохранение модели");
        synced.expect("синхронизация");

        let selected = read_selected_model(SYNC_PROJECT).await.unwrap();
        let expected = model_file_name(id, &name);
        assert_eq!(
            selected.as_deref(),
            Some(expected.as_str()),
            "выбор только что сохранённой модели не должен теряться (раунд {round})"
        );
    }
}

fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(*byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn model_request_headers(
    project: &str,
    name: &str,
    url: Option<&str>,
    id: Option<i64>,
    slim: Option<bool>,
) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("Project-Name", HeaderValue::from_str(project).unwrap());
    headers.insert("Model-Name", HeaderValue::from_str(name).unwrap());
    if let Some(url) = url {
        headers.insert("Model-Url", HeaderValue::from_str(url).unwrap());
    }
    if let Some(id) = id {
        headers.insert("Model-Id", HeaderValue::from_str(&id.to_string()).unwrap());
    }
    if let Some(slim) = slim {
        headers.insert(
            "Model-Slim",
            HeaderValue::from_static(if slim { "true" } else { "false" }),
        );
    }
    headers
}

fn raw_body(bytes: Vec<u8>) -> tauri::ipc::InvokeBody {
    tauri::ipc::InvokeBody::Raw(bytes)
}

#[test]
fn parse_player_model_request_reads_headers_and_raw_body() {
    let headers = model_request_headers(
        "proj",
        &percent_encode("Герой"),
        Some("https://cdn/9.cpm"),
        Some(9),
        Some(true),
    );
    let body = raw_body(vec![0x53, 1, 2, 255]);

    let payload = parse_player_model_request(&headers, &body).unwrap();

    assert_eq!(payload.project_name, "proj");
    assert_eq!(payload.name, "Герой");
    assert_eq!(payload.url.as_deref(), Some("https://cdn/9.cpm"));
    assert_eq!(payload.model_id, Some(9));
    assert_eq!(payload.slim, Some(true));
    assert_eq!(payload.format, None);
    assert_eq!(payload.data, Some(vec![0x53, 1, 2, 255]));
}

#[test]
fn parse_player_model_request_treats_missing_headers_and_empty_body_as_absent_fields() {
    let headers = model_request_headers("proj", "hero", None, None, Some(false));
    let body = raw_body(Vec::new());

    let payload = parse_player_model_request(&headers, &body).unwrap();

    assert_eq!(payload.url, None);
    assert_eq!(payload.model_id, None);
    assert_eq!(payload.slim, Some(false));
    assert_eq!(payload.format, None);
    assert_eq!(payload.data, None);
}

#[test]
fn parse_player_model_request_rejects_json_body() {
    let headers = model_request_headers("proj", "hero", None, None, None);
    let body = tauri::ipc::InvokeBody::Json(serde_json::json!({ "data": [1, 2, 3] }));

    let error = parse_player_model_request(&headers, &body).unwrap_err();

    assert!(
        error.to_string().contains("бинарным телом"),
        "русская ошибка формата тела: {error}"
    );
}

#[test]
fn parse_player_model_request_requires_project_and_name_headers() {
    let body = raw_body(Vec::new());
    let headers = model_request_headers("proj", "hero", None, None, None);

    let mut without_project = headers.clone();
    without_project.remove("Project-Name");
    let error = parse_player_model_request(&without_project, &body).unwrap_err();
    assert!(
        error.to_string().contains("Project-Name"),
        "ошибка: {error}"
    );

    let mut without_name = headers;
    without_name.remove("Model-Name");
    let error = parse_player_model_request(&without_name, &body).unwrap_err();
    assert!(error.to_string().contains("Model-Name"), "ошибка: {error}");
}

#[test]
fn parse_player_model_request_rejects_broken_optional_headers() {
    let body = raw_body(Vec::new());

    let mut broken_slim = model_request_headers("proj", "hero", None, None, None);
    broken_slim.insert("Model-Slim", HeaderValue::from_static("maybe"));
    let error = parse_player_model_request(&broken_slim, &body).unwrap_err();
    assert!(error.to_string().contains("Model-Slim"), "ошибка: {error}");

    let mut broken_id = model_request_headers("proj", "hero", None, None, None);
    broken_id.insert("Model-Id", HeaderValue::from_static("9x"));
    let error = parse_player_model_request(&broken_id, &body).unwrap_err();
    assert!(error.to_string().contains("Model-Id"), "ошибка: {error}");
}

#[test]
fn parse_player_model_request_reads_model_format_header() {
    let body = raw_body(Vec::new());

    let mut bbmodel = model_request_headers("proj", "hero", None, None, None);
    bbmodel.insert("Model-Format", HeaderValue::from_static("bbmodel"));
    let payload = parse_player_model_request(&bbmodel, &body).unwrap();
    assert_eq!(payload.format, Some(ModelFormat::Bbmodel));

    let mut cpm = model_request_headers("proj", "hero", None, None, None);
    cpm.insert("Model-Format", HeaderValue::from_static("cpm"));
    let payload = parse_player_model_request(&cpm, &body).unwrap();
    assert_eq!(payload.format, Some(ModelFormat::Cpm));
}

#[test]
fn parse_player_model_request_rejects_unknown_model_format_header() {
    let body = raw_body(Vec::new());
    let mut headers = model_request_headers("proj", "hero", None, None, None);
    headers.insert("Model-Format", HeaderValue::from_static("gltf"));

    let error = parse_player_model_request(&headers, &body).unwrap_err();

    assert!(
        error.to_string().contains("Model-Format"),
        "ошибка: {error}"
    );
    assert!(matches!(
        error.downcast_ref::<LauncherError>(),
        Some(LauncherError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn save_player_model_writes_bbmodel_format_from_header() {
    let _guard = LauncherDirGuard::acquire("cpm_header_bbmodel").await;

    let mut headers = model_request_headers("proj", "Hero", None, None, None);
    headers.insert("Model-Format", HeaderValue::from_static("bbmodel"));
    let body = raw_body(b"model".to_vec());

    let payload = parse_player_model_request(&headers, &body).unwrap();
    save_player_model_inner(
        SYNC_PROJECT,
        payload.name,
        payload.url,
        payload.model_id,
        payload.slim,
        payload.data,
        payload.format,
    )
    .await
    .expect("сохранение bbmodel по заголовку");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models[0].format, Some(ModelFormat::Bbmodel));
}

#[tokio::test]
async fn save_player_model_header_absent_writes_cpm() {
    let _guard = LauncherDirGuard::acquire("cpm_header_default").await;
    let headers = model_request_headers("proj", "Hero", None, None, None);
    let body = raw_body(b"model".to_vec());

    let payload = parse_player_model_request(&headers, &body).unwrap();
    save_player_model_inner(
        SYNC_PROJECT,
        payload.name,
        payload.url,
        payload.model_id,
        payload.slim,
        payload.data,
        payload.format,
    )
    .await
    .expect("сохранение без заголовка формата");

    let manifest = read_manifest(SYNC_PROJECT).await.unwrap();
    assert_eq!(manifest.models[0].format, Some(ModelFormat::Cpm));
}

#[test]
fn decode_percent_header_restores_unicode_and_escapes() {
    assert_eq!(
        decode_percent_header(&percent_encode("Модель 100%"), "Model-Name").unwrap(),
        "Модель 100%"
    );
    assert_eq!(
        decode_percent_header("plain-value", "Model-Name").unwrap(),
        "plain-value"
    );
    assert_eq!(
        decode_percent_header("a%20b+c", "Model-Name").unwrap(),
        "a b+c"
    );
}

#[test]
fn decode_percent_header_reports_broken_escapes() {
    let error = decode_percent_header("a%G1", "Model-Name").unwrap_err();
    assert!(error.to_string().contains("Model-Name"), "ошибка: {error}");

    let error = decode_percent_header("trailing%", "Model-Name").unwrap_err();
    assert!(error.to_string().contains("Model-Name"), "ошибка: {error}");

    let error = decode_percent_header("a%+5", "Model-Name").unwrap_err();
    assert!(error.to_string().contains("Model-Name"), "ошибка: {error}");
}

#[tokio::test]
async fn read_cpm_project_file_rejects_unapproved_path() {
    let dir = crate::test_support::TempDir::new("read_cpm_unapproved");
    let path = dir.0.join("model.cpmproject");
    std::fs::write(&path, b"data").expect("файл-заглушка");

    let error = read_cpm_project_file(path.to_string_lossy().into_owned())
        .await
        .err()
        .expect("путь вне разрешённых каталогов должен отклоняться");

    assert_eq!(
        error.code, "invalid_input",
        "ожидается InvalidInput: {error:?}"
    );
}
