use super::*;
use crate::auth::storage;
use crate::commands::auth::wipe_project_credentials;
use crate::launcher_server::downloader::test_support::{
    api_context, mock_sync_page, state_with_folders, state_with_server,
};
use crate::launcher_server::downloader::{build_auth_client, download_sync_files};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::test_support::{
    rotation_payload, seed_online_project, sha1_hex, LauncherDirGuard, MockEnv,
};
use crate::utils::http::http_client;
use crate::utils::step_events::test_capture::{
    assert_launch_failed, assert_launch_finished, captured_terminals,
};
use crate::utils::step_events::StepChannel;
use mockito::{Matcher, Server};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

#[tokio::test]
async fn sync_downloads_missing_and_changed_files_and_skips_intact() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_sync").await;

    let alpha = b"alpha config".to_vec();
    let beta = b"beta jar".to_vec();
    let gamma = b"gamma".to_vec();

    let alpha_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/settings.json"}).to_string(),
        ))
        .match_header("authorization", "Bearer test-token")
        .with_status(200)
        .with_body(alpha.clone())
        .create_async()
        .await;
    let beta_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "mods/a.jar"}).to_string(),
        ))
        .match_header("authorization", "Bearer test-token")
        .with_status(200)
        .with_body(beta.clone())
        .create_async()
        .await;

    let list = HashMap::from([
        ("configs/settings.json".to_string(), sha1_hex(&alpha)),
        ("mods/a.jar".to_string(), sha1_hex(&beta)),
        ("configs/ok.json".to_string(), sha1_hex(&gamma)),
    ]);

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("configs/ok.json"), &gamma).unwrap();
    std::fs::write(base.join("mods/a.jar"), b"stale").unwrap();

    let ctx = api_context(&server).await;
    let step = StepHandle::start("files.download", "Скачивание файлов");
    let report = sync_server_files(&ctx, &list, &base, step, &FILES_SOURCE, |key: &str| {
        PathBuf::from(key)
    })
    .await
    .expect("синхронизация файлов");

    assert_eq!(report.total, 3);
    assert_eq!(report.downloaded, 2);
    assert!(!report.skipped);
    assert_eq!(
        std::fs::read(base.join("configs/settings.json")).unwrap(),
        alpha
    );
    assert_eq!(std::fs::read(base.join("mods/a.jar")).unwrap(), beta);
    assert_eq!(std::fs::read(base.join("configs/ok.json")).unwrap(), gamma);

    alpha_mock.assert_async().await;
    beta_mock.assert_async().await;
}

#[tokio::test]
async fn sync_server_files_does_not_delete_extra_files() {
    let MockEnv { dir, server } = MockEnv::acquire("files_sync_keeps_extra").await;
    let intact = b"intact mod".to_vec();
    let list = HashMap::from([("mods/a.jar".to_string(), sha1_hex(&intact))]);

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("mods/a.jar"), &intact).unwrap();
    std::fs::write(base.join("mods/extra.jar"), b"user mod").unwrap();

    let ctx = api_context(&server).await;
    let step = StepHandle::start("sync.download", "Синхронизация обязательных папок");
    let report = sync_server_files(&ctx, &list, &base, step, &SYNC_SOURCE, |key: &str| {
        PathBuf::from(key)
    })
    .await
    .expect("синхронизация без удаления");

    assert_eq!(report.downloaded, 0);
    assert_eq!(
        std::fs::read(base.join("mods/extra.jar")).unwrap(),
        b"user mod",
        "шаг синхронизации не удаляет лишние файлы — это делает только sync.clean"
    );
}

#[tokio::test]
async fn sync_reports_error_when_downloaded_hash_mismatches() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_sync_bad_hash").await;
    server
        .mock("POST", "/v1/launcher/files/download")
        .with_status(200)
        .with_body("corrupt bytes")
        .create_async()
        .await;

    let expected_hash = sha1_hex(b"good bytes");
    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("mods/a.jar"), b"stale").unwrap();

    let list = HashMap::from([("mods/a.jar".to_string(), expected_hash)]);
    let ctx = api_context(&server).await;
    let step = StepHandle::start("files.download", "Скачивание файлов");
    let result = sync_server_files(&ctx, &list, &base, step, &FILES_SOURCE, |key: &str| {
        PathBuf::from(key)
    })
    .await;

    assert!(
        result.is_err(),
        "несовпадающий хеш должен давать ошибку, а не успешный отчёт"
    );
    assert_eq!(
            std::fs::read(base.join("mods/a.jar")).unwrap(),
            b"stale",
            "битая загрузка не должна перезаписывать существующий файл: прежнее содержимое переживает сбой"
        );
}

#[tokio::test]
async fn sync_rejects_unsafe_paths_from_server() {
    let dir = LauncherDirGuard::acquire("files_unsafe").await;
    let server = Server::new_async().await;

    let list = HashMap::from([("../evil.jar".to_string(), "hash".to_string())]);
    let ctx = api_context(&server).await;
    let step = StepHandle::start("files.download", "Скачивание файлов");
    let result = sync_server_files(
        &ctx,
        &list,
        &dir.project_dir("Cordelia"),
        step,
        &FILES_SOURCE,
        |key: &str| PathBuf::from(key),
    )
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn sync_rejects_empty_and_curdir_paths_from_server() {
    let dir = LauncherDirGuard::acquire("files_unsafe_empty").await;
    let server = Server::new_async().await;
    let ctx = api_context(&server).await;

    for key in ["", ".", "./"] {
        let list = HashMap::from([(key.to_string(), "hash".to_string())]);
        let step = StepHandle::start("files.download", "Скачивание файлов");
        let result = sync_server_files(
            &ctx,
            &list,
            &dir.project_dir("Cordelia"),
            step,
            &FILES_SOURCE,
            |key: &str| PathBuf::from(key),
        )
        .await;

        assert!(
            result.is_err(),
            "путь {key:?} не должен приниматься: он указывает на саму папку проекта"
        );
    }
}

#[tokio::test]
async fn download_all_files_redownloads_changed_server_file() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_entry_changed").await;

    let fresh = b"fresh config v2".to_vec();
    let intact = b"intact bytes".to_vec();

    let list_mock = server
        .mock("GET", "/v1/launcher/files/list")
        .with_status(200)
        .with_body(
            json!({
                "configs/settings.json": sha1_hex(&fresh),
                "configs/intact.json": sha1_hex(&intact),
            })
            .to_string(),
        )
        .create_async()
        .await;
    let changed_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/settings.json"}).to_string(),
        ))
        .with_status(200)
        .with_body(fresh.clone())
        .create_async()
        .await;
    let intact_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/intact.json"}).to_string(),
        ))
        .expect(0)
        .with_status(200)
        .with_body(intact.clone())
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::write(base.join("configs/settings.json"), b"stale local").unwrap();
    std::fs::write(base.join("configs/intact.json"), &intact).unwrap();

    let state = state_with_server(&server.url(), "test-token");

    let report = download_all_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация файлов сервера");

    assert_eq!(report.total, 2);
    assert_eq!(report.downloaded, 1);
    assert!(!report.skipped);
    assert_eq!(
        std::fs::read(base.join("configs/settings.json")).unwrap(),
        fresh
    );
    assert_eq!(
        std::fs::read(base.join("configs/intact.json")).unwrap(),
        intact
    );

    list_mock.assert_async().await;
    changed_mock.assert_async().await;
    intact_mock.assert_async().await;
}

#[tokio::test]
async fn download_sync_files_retries_after_401_with_rotated_token() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_auth_retry").await;
    let _capture = test_capture::CaptureGuard::new();

    let fresh = b"fresh config".to_vec();

    let expired_list = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Any)
        .match_header("authorization", "Bearer access-stale")
        .with_status(401)
        .with_body("expired")
        .create_async()
        .await;
    let refresh_mock = server
        .mock("POST", "/v1/common/auth/refresh")
        .match_body(Matcher::PartialJsonString(
            json!({"refresh_token": "tok-old"}).to_string(),
        ))
        .with_status(200)
        .with_body(rotation_payload("access-2", "tok-new"))
        .create_async()
        .await;
    let rotated_list = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Any)
        .match_header("authorization", "Bearer access-2")
        .with_status(200)
        .with_body(json!({"configs/settings.json": sha1_hex(&fresh)}).to_string())
        .create_async()
        .await;
    let download_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_header("authorization", "Bearer access-2")
        .with_status(200)
        .with_body(fresh.clone())
        .create_async()
        .await;

    seed_online_project("Cordelia", &server.url()).await;
    std::fs::create_dir_all(dir.project_dir("Cordelia").join("configs")).unwrap();
    storage::save_fallback("Cordelia", "tester", "refresh_token", "tok-old")
        .expect("сохранение refresh-токена");

    let state = state_with_server(&server.url(), "access-stale");
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация после ротации токена");

    assert_eq!(report.downloaded, 1);
    assert_eq!(
        std::fs::read(dir.project_dir("Cordelia").join("configs/settings.json")).unwrap(),
        fresh
    );
    assert_eq!(
        state
            .lock()
            .await
            .session
            .as_ref()
            .expect("сессия")
            .access_token,
        "access-2",
        "токен сессии должен обновиться после ротации"
    );

    expired_list.assert_async().await;
    refresh_mock.assert_async().await;
    rotated_list.assert_async().await;
    download_mock.assert_async().await;
}

#[tokio::test]
async fn download_sync_files_updates_changed_and_keeps_extra_user_files() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync").await;
    let _capture = test_capture::CaptureGuard::new();

    let fresh = b"fresh config".to_vec();
    let intact = b"intact config".to_vec();

    let list_mock = mock_sync_page(
        &mut server,
        0,
        json!({
            "configs/a.json": sha1_hex(&fresh),
            "configs/b.json": sha1_hex(&intact),
        }),
        None,
    )
    .await;

    let changed_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/a.json"}).to_string(),
        ))
        .with_status(200)
        .with_body(fresh.clone())
        .create_async()
        .await;
    let intact_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/b.json"}).to_string(),
        ))
        .expect(0)
        .with_status(200)
        .with_body(intact.clone())
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::write(base.join("configs/a.json"), b"stale").unwrap();
    std::fs::write(base.join("configs/b.json"), &intact).unwrap();
    std::fs::write(base.join("configs/user-notes.txt"), b"mine").unwrap();

    let state = state_with_server(&server.url(), "test-token");
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация обязательных файлов");

    assert_eq!(report.total, 2);
    assert_eq!(report.downloaded, 1);
    assert_eq!(
        std::fs::read(base.join("configs/a.json")).unwrap(),
        fresh,
        "изменившийся файл должен перекачаться"
    );
    assert_eq!(
        std::fs::read(base.join("configs/b.json")).unwrap(),
        intact,
        "совпадающий по хешу файл не перезаписывается"
    );
    assert_eq!(
        std::fs::read(base.join("configs/user-notes.txt")).unwrap(),
        b"mine",
        "файл пользователя вне списка сервера не трогается"
    );
    changed_mock.assert_async().await;
    intact_mock.assert_async().await;
    list_mock.assert_async().await;
    assert_launch_finished("sync.list");
    assert_launch_finished("sync.download");
}

#[tokio::test]
async fn download_sync_files_missing_endpoint_keeps_user_files() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_404").await;
    let _capture = test_capture::CaptureGuard::new();
    let list_mock = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Any)
        .with_status(404)
        .with_body("not found")
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

    let state = state_with_server(&server.url(), "test-token");
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("недоступный эндпоинт не должен ломать запуск");

    assert_eq!(report.total, 0);
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine",
        "без ответа сервера пользовательские файлы не удаляются"
    );
    list_mock.assert_async().await;
    assert_launch_finished("sync.list");
    assert_launch_finished("sync.download");
}

#[tokio::test]
async fn download_sync_files_empty_list_keeps_user_files() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_empty").await;
    let _capture = test_capture::CaptureGuard::new();
    let list_mock = mock_sync_page(&mut server, 0, json!({}), Some("0")).await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

    let state = state_with_server(&server.url(), "test-token");
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("пустой список синхронизации");

    assert_eq!(report.total, 0);
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine",
        "пустой список не означает очистку папок"
    );
    list_mock.assert_async().await;
    assert_launch_finished("sync.list");
    assert_launch_finished("sync.download");
}

#[tokio::test]
async fn download_sync_files_offline_profile_skips_sync() {
    let dir = LauncherDirGuard::acquire("mandatory_sync_offline").await;
    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

    let state = Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: "Cordelia".to_string(),
            online: false,
            ..ProjectConfig::default()
        },
        ..GlobalState::default()
    });

    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("одиночный профиль");

    assert_eq!(report.total, 0);
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine"
    );
}

#[tokio::test]
async fn download_file_error_body_is_bounded() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_error_body").await;
    let padding = "x".repeat(2 * 1024 * 1024);
    server
        .mock("POST", "/v1/launcher/files/download")
        .with_status(500)
        .with_body(format!("boom-{padding}"))
        .create_async()
        .await;

    let dest = dir.project_dir("Cordelia").join("mods/a.jar");
    let error = download_file(http_client(), &dest, "mods/a.jar", &server.url())
        .await
        .expect_err("ошибка сервера должна пробрасываться");

    let rendered = error.to_string();
    assert!(
        !rendered.contains(&padding),
        "тело ошибки не должно попадать в сообщение целиком: {}",
        rendered.len()
    );
    assert!(
        rendered.contains("не прочитано"),
        "ошибка должна называть причину непрочитанного тела: {rendered}"
    );
    assert!(!dest.exists(), "файл назначения не должен появиться");
}

#[tokio::test]
async fn download_all_files_retries_after_401_with_rotated_token() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_auth_retry").await;

    let fresh = b"fresh config".to_vec();

    let expired_list = server
        .mock("GET", "/v1/launcher/files/list")
        .match_header("authorization", "Bearer access-stale")
        .with_status(401)
        .with_body("expired")
        .create_async()
        .await;
    let refresh_mock = server
        .mock("POST", "/v1/common/auth/refresh")
        .match_body(Matcher::PartialJsonString(
            json!({"refresh_token": "tok-old"}).to_string(),
        ))
        .with_status(200)
        .with_body(rotation_payload("access-2", "tok-new"))
        .create_async()
        .await;
    let rotated_list = server
        .mock("GET", "/v1/launcher/files/list")
        .match_header("authorization", "Bearer access-2")
        .with_status(200)
        .with_body(json!({"configs/settings.json": sha1_hex(&fresh)}).to_string())
        .create_async()
        .await;
    let download_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_header("authorization", "Bearer access-2")
        .with_status(200)
        .with_body(fresh.clone())
        .create_async()
        .await;

    seed_online_project("Cordelia", &server.url()).await;
    storage::save_fallback("Cordelia", "tester", "refresh_token", "tok-old")
        .expect("сохранение refresh-токена");

    let state = state_with_server(&server.url(), "access-stale");

    let report = download_all_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация после ротации токена");

    assert_eq!(report.downloaded, 1);
    assert!(!report.skipped);
    assert_eq!(
        std::fs::read(dir.project_dir("Cordelia").join("configs/settings.json")).unwrap(),
        fresh
    );
    assert_eq!(
        state
            .lock()
            .await
            .session
            .as_ref()
            .expect("сессия")
            .access_token,
        "access-2",
        "токен сессии должен обновиться после ротации"
    );
    assert_eq!(
        storage::get_credential("Cordelia", "tester", "refresh_token")
            .await
            .expect("токен хранилища"),
        "tok-new",
        "refresh-токен должен перезаписаться ротацией"
    );

    expired_list.assert_async().await;
    refresh_mock.assert_async().await;
    rotated_list.assert_async().await;
    download_mock.assert_async().await;

    wipe_project_credentials("Cordelia", &["tester".to_string()])
        .await
        .expect("очистка хранилища");
}

#[tokio::test]
async fn download_file_overwrites_existing_content() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_overwrite").await;
    server
        .mock("POST", "/v1/launcher/files/download")
        .with_status(200)
        .with_body("fresh")
        .create_async()
        .await;

    let dest = dir.project_dir("Cordelia").join("mods/a.jar");
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::write(&dest, b"old").unwrap();

    download_file(http_client(), &dest, "mods/a.jar", &server.url())
        .await
        .expect("скачивание");

    assert_eq!(std::fs::read(&dest).unwrap(), b"fresh");
}

async fn mock_download_body(server: &mut Server, body: Vec<u8>) {
    server
        .mock("POST", "/v1/launcher/files/download")
        .with_status(200)
        .with_body(body)
        .create_async()
        .await;
}

async fn verify_download(
    server: &Server,
    dir: &LauncherDirGuard,
    expected: Option<&str>,
) -> Result<(), anyhow::Error> {
    let dest = dir.project_dir("Cordelia").join("mods/a.jar");
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();

    download_and_verify(
        &build_auth_client("test-token").expect("клиент"),
        &dest,
        "mods/a.jar",
        &server.url(),
        expected,
    )
    .await
}

#[tokio::test]
async fn download_and_verify_keeps_file_with_matching_hash() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_hash_ok").await;
    let body = b"good bytes".to_vec();
    mock_download_body(&mut server, body.clone()).await;

    verify_download(&server, &dir, Some(&sha1_hex(&body)))
        .await
        .expect("скачивание с проверкой хеша");

    let dest = dir.project_dir("Cordelia").join("mods/a.jar");
    assert_eq!(std::fs::read(&dest).unwrap(), body);
}

#[tokio::test]
async fn download_and_verify_deletes_file_with_mismatched_hash() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_hash_bad").await;
    mock_download_body(&mut server, b"corrupt bytes".to_vec()).await;

    let result = verify_download(
        &server,
        &dir,
        Some("0000000000000000000000000000000000000000"),
    )
    .await;

    assert!(result.is_err(), "битая загрузка должна быть ошибкой");
    assert!(
        !dir.project_dir("Cordelia").join("mods/a.jar").exists(),
        "файл с неверным хешем должен быть удалён"
    );
}

fn state_with_sync_folders(server_url: &str, folders: &[&str]) -> Mutex<GlobalState> {
    state_with_folders(server_url, folders, &[])
}

#[tokio::test]
async fn download_sync_files_removes_extra_in_sync_folders_and_keeps_outside() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_folders_clean").await;
    let _capture = test_capture::CaptureGuard::new();

    let mod_jar = b"mod jar".to_vec();
    let fresh_config = b"fresh config".to_vec();
    let list_mock = mock_sync_page(
        &mut server,
        0,
        json!({
            "mods/a.jar": sha1_hex(&mod_jar),
            "configs/a.json": sha1_hex(&fresh_config),
        }),
        Some("2"),
    )
    .await;
    let changed_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/a.json"}).to_string(),
        ))
        .with_status(200)
        .with_body(fresh_config.clone())
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::create_dir_all(base.join("configs/nested")).unwrap();
    std::fs::write(base.join("mods/a.jar"), &mod_jar).unwrap();
    std::fs::write(base.join("mods/extra.jar"), b"extra mod").unwrap();
    std::fs::write(base.join("configs/a.json"), b"stale").unwrap();
    std::fs::write(base.join("configs/nested/extra.json"), b"extra cfg").unwrap();
    std::fs::write(base.join("options.txt"), b"fov:90").unwrap();

    let state = state_with_sync_folders(&server.url(), &["mods", "configs"]);
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("полная синхронизация папок");

    assert_eq!(report.total, 2);
    assert_eq!(report.downloaded, 1);
    assert_eq!(std::fs::read(base.join("mods/a.jar")).unwrap(), mod_jar);
    assert_eq!(
        std::fs::read(base.join("configs/a.json")).unwrap(),
        fresh_config
    );
    assert!(
        !base.join("mods/extra.jar").exists(),
        "лишний мод в syncFolders удаляется"
    );
    assert!(
        !base.join("configs/nested/extra.json").exists(),
        "лишний вложенный файл в syncFolders удаляется"
    );
    assert_eq!(
        std::fs::read(base.join("options.txt")).unwrap(),
        b"fov:90",
        "файл вне syncFolders не трогается"
    );
    list_mock.assert_async().await;
    changed_mock.assert_async().await;
    assert_launch_finished("sync.list");
    assert_launch_finished("sync.download");
    assert_launch_finished("sync.clean");
}

#[tokio::test]
async fn download_sync_files_empty_sync_folders_skips_sync_and_keeps_files() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_empty_folders").await;
    let _capture = test_capture::CaptureGuard::new();
    let no_list = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Any)
        .expect(0)
        .with_status(200)
        .with_body("{}")
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("mods/user.jar"), b"mine").unwrap();

    let state = state_with_sync_folders(&server.url(), &[]);
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("пустой syncFolders");

    assert_eq!(report.total, 0);
    assert_eq!(std::fs::read(base.join("mods/user.jar")).unwrap(), b"mine");
    no_list.assert_async().await;
    assert_launch_finished("sync.list");
    assert_launch_finished("sync.download");
    assert_launch_finished("sync.clean");
}

#[tokio::test]
async fn download_sync_files_download_error_skips_cleanup_and_keeps_files() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_download_fail").await;
    let _capture = test_capture::CaptureGuard::new();
    let fresh = b"fresh".to_vec();
    let list_mock = mock_sync_page(
        &mut server,
        0,
        json!({"mods/a.jar": sha1_hex(&fresh)}),
        Some("1"),
    )
    .await;
    let failed_download = server
        .mock("POST", "/v1/launcher/files/download")
        .expect_at_least(1)
        .with_status(500)
        .with_body("boom")
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("mods/a.jar"), b"stale").unwrap();
    std::fs::write(base.join("mods/extra.jar"), b"extra").unwrap();

    let state = state_with_sync_folders(&server.url(), &["mods"]);
    let result = download_sync_files("Cordelia".to_string(), &state).await;

    assert!(result.is_err(), "ошибка загрузки должна прерывать синк");
    assert_eq!(std::fs::read(base.join("mods/a.jar")).unwrap(), b"stale");
    assert_eq!(
        std::fs::read(base.join("mods/extra.jar")).unwrap(),
        b"extra",
        "при ошибке загрузки очистка не запускается"
    );
    list_mock.assert_async().await;
    failed_download.assert_async().await;
    assert_launch_failed("sync.download");
    assert!(
        captured_terminals("sync.clean", Some(StepChannel::Launch)).is_empty(),
        "шаг очистки не должен открываться после ошибки загрузки"
    );
}

#[tokio::test]
async fn download_sync_files_missing_endpoint_keeps_sync_folder_files() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("mandatory_sync_404_folder").await;
    let _capture = test_capture::CaptureGuard::new();
    let list_mock = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Any)
        .with_status(404)
        .with_body("not found")
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("mods/extra.jar"), b"mine").unwrap();

    let state = state_with_sync_folders(&server.url(), &["mods"]);
    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("недоступный эндпоинт не ломает запуск");

    assert_eq!(report.total, 0);
    assert_eq!(std::fs::read(base.join("mods/extra.jar")).unwrap(), b"mine");
    list_mock.assert_async().await;
    assert_launch_finished("sync.list");
    assert_launch_finished("sync.download");
    assert_launch_finished("sync.clean");
}

#[tokio::test]
async fn download_all_files_keeps_user_files_in_additive_folders() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("files_additive_user").await;
    let _capture = test_capture::CaptureGuard::new();
    let fresh = b"fresh config".to_vec();
    let list_mock = server
        .mock("GET", "/v1/launcher/files/list")
        .with_status(200)
        .with_body(json!({"configs/a.json": sha1_hex(&fresh)}).to_string())
        .create_async()
        .await;
    let download_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "configs/a.json"}).to_string(),
        ))
        .with_status(200)
        .with_body(fresh.clone())
        .create_async()
        .await;

    let base = dir.project_dir("Cordelia");
    std::fs::create_dir_all(base.join("configs")).unwrap();
    std::fs::write(base.join("configs/a.json"), b"stale").unwrap();
    std::fs::write(base.join("configs/user.json"), b"mine").unwrap();

    let state = state_with_server(&server.url(), "test-token");
    let report = download_all_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация обязательных файлов");

    assert_eq!(report.downloaded, 1);
    assert_eq!(std::fs::read(base.join("configs/a.json")).unwrap(), fresh);
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine",
        "обязательные файлы не удаляют пользовательские файлы в папках"
    );
    list_mock.assert_async().await;
    download_mock.assert_async().await;
    assert_launch_finished("files.list");
    assert_launch_finished("files.download");
}

#[tokio::test]
async fn download_and_verify_skips_check_without_expected_hash() {
    let MockEnv { dir, mut server } = MockEnv::acquire("files_no_hash").await;
    mock_download_body(&mut server, b"any bytes".to_vec()).await;

    verify_download(&server, &dir, None)
        .await
        .expect("скачивание без хеша");

    let dest = dir.project_dir("Cordelia").join("mods/a.jar");
    assert_eq!(std::fs::read(&dest).unwrap(), b"any bytes");
}

#[tokio::test]
async fn file_downloader_reuses_closure_and_propagates_server_errors() {
    let MockEnv { dir, mut server } = MockEnv::acquire("file_downloader_reuse").await;
    let alpha = b"alpha bytes".to_vec();
    let ok_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "mods/a.jar"}).to_string(),
        ))
        .expect(2)
        .with_status(200)
        .with_body(alpha.clone())
        .create_async()
        .await;
    let fail_mock = server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(
            json!({"url": "mods/b.jar"}).to_string(),
        ))
        .expect(1)
        .with_status(500)
        .with_body("boom")
        .create_async()
        .await;

    let downloader = file_downloader(
        build_auth_client("test-token").expect("клиент"),
        server.url(),
    );
    let dest = dir.project_dir("Cordelia").join("mods/a.jar");
    downloader("mods/a.jar".to_string(), dest.clone())
        .await
        .expect("первое скачивание");
    downloader("mods/a.jar".to_string(), dest.clone())
        .await
        .expect("повторное скачивание");
    let error = downloader(
        "mods/b.jar".to_string(),
        dir.project_dir("Cordelia").join("mods/b.jar"),
    )
    .await
    .expect_err("ошибка сервера должна пробрасываться");

    assert_eq!(std::fs::read(&dest).unwrap(), alpha);
    assert!(error.to_string().contains("500"), "{error}");
    ok_mock.assert_async().await;
    fail_mock.assert_async().await;
}

#[tokio::test]
async fn sync_folder_set_offline_profile_returns_none() {
    let state = Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: "Cordelia".to_string(),
            online: false,
            ..ProjectConfig::default()
        },
        ..GlobalState::default()
    });
    let fetch_called = AtomicBool::new(false);
    let result = sync_folder_set(
        "Cordelia",
        &state,
        &SYNC_SOURCE,
        &["mods".to_string()],
        "[sync] Список syncFolders пуст — синхронизация папок пропущена",
        "Не удалось синхронизировать обязательные папки",
        |_client, _server_url, _project_name| {
            fetch_called.store(true, Ordering::SeqCst);
            Box::pin(async { Ok(None) })
        },
    )
    .await
    .expect("офлайн-профиль");

    assert!(result.is_none());
    assert!(!fetch_called.load(Ordering::SeqCst));
}

async fn run_sync_folder_set<F>(
    label: &str,
    folders: &[&str],
    fetch: F,
) -> Result<Option<FolderSync>>
where
    F: for<'a> Fn(
            &'a Client,
            &'a str,
            &'a str,
        ) -> BoxFuture<'a, Result<Option<HashMap<String, String>>>>
        + Send
        + Sync,
{
    let _dir = LauncherDirGuard::acquire(label).await;
    let server = Server::new_async().await;
    let state = state_with_server(&server.url(), "test-token");
    let folders: Vec<String> = folders.iter().map(|folder| folder.to_string()).collect();
    sync_folder_set(
        "Cordelia",
        &state,
        &SYNC_SOURCE,
        &folders,
        "[sync] Список syncFolders пуст — синхронизация папок пропущена",
        "Не удалось синхронизировать обязательные папки",
        fetch,
    )
    .await
}

#[tokio::test]
async fn sync_folder_set_propagates_fetch_errors() {
    let error = run_sync_folder_set(
        "folder_set_fetch_error",
        &["mods"],
        |_client, _server_url, _project| {
            Box::pin(async { Err(anyhow::anyhow!("сбой списка")) })
        },
    )
    .await
    .map(|_| ())
    .expect_err("ошибка списка должна пробрасываться");

    assert!(error.to_string().contains("сбой списка"), "{error}");
}

#[tokio::test]
async fn sync_folder_set_applies_context_to_sync_errors() {
    let error = run_sync_folder_set(
        "folder_set_sync_error",
        &["mods"],
        |_client, _server_url, _project| {
            Box::pin(async {
                Ok(Some(HashMap::from([(
                    "../evil.jar".to_string(),
                    "hash".to_string(),
                )])))
            })
        },
    )
    .await
    .map(|_| ())
    .expect_err("небезопасный путь должен отклоняться");

    let rendered = format!("{error:#}");
    assert!(
        rendered.contains("Не удалось синхронизировать обязательные папки"),
        "{rendered}"
    );
    assert!(rendered.contains("недопустимый путь"), "{rendered}");
}

#[tokio::test]
async fn sync_folder_set_empty_folders_skips_fetch() {
    let fetch_called = AtomicBool::new(false);
    let sync = run_sync_folder_set("folder_set_empty", &[], |_client, _server_url, _project| {
        fetch_called.store(true, Ordering::SeqCst);
        Box::pin(async { Ok(Some(HashMap::new())) })
    })
    .await
    .expect("пустые папки")
    .expect("онлайн-профиль");

    assert!(sync.list.is_none());
    assert_eq!(sync.report.total, 0);
    assert_eq!(sync.report.downloaded, 0);
    assert!(sync.report.skipped);
    assert!(!fetch_called.load(Ordering::SeqCst));
}

#[test]
fn sync_sources_use_shared_endpoint_constants() {
    assert_eq!(OPTIONAL_MODS_SOURCE.endpoint, OPTIONAL_MODS_ENDPOINT);
    assert_eq!(SYNC_SOURCE.endpoint, SYNC_ENDPOINT);
    assert_eq!(OPTIONAL_MODS_ENDPOINT, "/v1/launcher/files/optional-mods");
    assert_eq!(SYNC_ENDPOINT, "/v1/launcher/files/sync");
}
