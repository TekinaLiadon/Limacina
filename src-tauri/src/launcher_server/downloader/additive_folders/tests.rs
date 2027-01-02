use super::super::{download_additive_files, download_sync_files};
use crate::launcher_server::downloader::test_support::{mock_sync_page, state_with_folders};
use crate::test_support::{seed_project_dir, sha1_hex, MockEnv};
use crate::utils::step_events::test_capture;
use crate::utils::step_events::test_capture::{
    assert_launch_failed, assert_launch_finished, captured_terminals,
};
use crate::utils::step_events::StepChannel;
use mockito::{Matcher, Server};
use serde_json::json;

async fn mock_additive_status(
    server: &mut Server,
    status: usize,
    body: &str,
    expect_hits: usize,
) -> mockito::Mock {
    server
        .mock("GET", "/v1/launcher/files/additive")
        .match_query(Matcher::Any)
        .expect(expect_hits)
        .with_status(status)
        .with_body(body)
        .create_async()
        .await
}

async fn mock_additive_list(server: &mut Server, files: &[(&str, &str)]) -> mockito::Mock {
    let body: std::collections::HashMap<&str, &str> = files.iter().copied().collect();
    mock_additive_status(server, 200, &json!(body).to_string(), 1).await
}

async fn add_download_mock(
    server: &mut Server,
    key: &str,
    body: Vec<u8>,
    expect_hits: usize,
) -> mockito::Mock {
    server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(json!({"url": key}).to_string()))
        .expect(expect_hits)
        .with_status(200)
        .with_body(body)
        .create_async()
        .await
}

#[tokio::test]
async fn download_additive_files_syncs_multiple_folders_and_keeps_user_files() {
    let MockEnv {
        dir, mut server, ..
    } = MockEnv::acquire("additive_sync_user_files").await;
    let _capture = test_capture::CaptureGuard::new();

    let fresh_config = b"fresh config".to_vec();
    let fresh_pack = b"fresh pack".to_vec();
    let intact = b"intact config".to_vec();
    let list_mock = mock_additive_list(
        &mut server,
        &[
            ("configs/settings.json", &sha1_hex(&fresh_config)),
            ("resourcepacks/pack.zip", &sha1_hex(&fresh_pack)),
            ("configs/intact.json", &sha1_hex(&intact)),
        ],
    )
    .await;
    let changed_mock = add_download_mock(
        &mut server,
        "configs/settings.json",
        fresh_config.clone(),
        1,
    )
    .await;
    let missing_mock =
        add_download_mock(&mut server, "resourcepacks/pack.zip", fresh_pack.clone(), 1).await;
    let intact_mock =
        add_download_mock(&mut server, "configs/intact.json", intact.clone(), 0).await;

    let base = dir.project_dir("Cordelia");
    seed_project_dir(&dir, "Cordelia", "configs", &[("user.json", b"mine")]);
    std::fs::create_dir_all(base.join("resourcepacks")).unwrap();
    std::fs::write(base.join("configs/settings.json"), b"stale").unwrap();
    std::fs::write(base.join("configs/intact.json"), &intact).unwrap();
    std::fs::write(base.join("resourcepacks/user.zip"), b"user pack").unwrap();

    let state = state_with_folders(&server.url(), &["mods"], &["configs", "resourcepacks"]);
    let report = download_additive_files("Cordelia".to_string(), &state)
        .await
        .expect("добавочная синхронизация");

    assert_eq!(
        (report.total, report.downloaded, report.skipped),
        (3, 2, false)
    );
    assert_eq!(
        std::fs::read(base.join("configs/settings.json")).unwrap(),
        fresh_config
    );
    assert_eq!(
        std::fs::read(base.join("resourcepacks/pack.zip")).unwrap(),
        fresh_pack
    );
    assert_eq!(
        std::fs::read(base.join("configs/intact.json")).unwrap(),
        intact
    );
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine",
        "пользовательский файл в добавочной папке не удаляется"
    );
    assert_eq!(
        std::fs::read(base.join("resourcepacks/user.zip")).unwrap(),
        b"user pack",
        "пользовательский файл во второй добавочной папке не удаляется"
    );
    list_mock.assert_async().await;
    changed_mock.assert_async().await;
    missing_mock.assert_async().await;
    intact_mock.assert_async().await;
    assert_launch_finished("additive.list");
    assert_launch_finished("additive.download");
    assert!(captured_terminals("sync.clean", Some(StepChannel::Launch)).is_empty());
}

#[tokio::test]
async fn download_additive_files_empty_folders_skips_endpoint() {
    let MockEnv {
        dir, mut server, ..
    } = MockEnv::acquire("additive_empty_folders").await;
    let _capture = test_capture::CaptureGuard::new();
    let no_list = mock_additive_status(&mut server, 200, "{}", 0).await;
    let base = dir.project_dir("Cordelia");
    seed_project_dir(&dir, "Cordelia", "configs", &[("user.json", b"mine")]);

    let state = state_with_folders(&server.url(), &["mods"], &[]);
    let report = download_additive_files("Cordelia".to_string(), &state)
        .await
        .expect("пустой additiveFolders");

    assert_eq!(report.total, 0);
    assert_eq!(report.downloaded, 0);
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine"
    );
    no_list.assert_async().await;
    assert_launch_finished("additive.list");
    assert_launch_finished("additive.download");
}

#[tokio::test]
async fn download_additive_files_list_errors_keep_user_files() {
    for (status, body) in [(404usize, "not found"), (500, "boom")] {
        let label = format!("additive_list_error_{status}");
        let MockEnv {
            dir, mut server, ..
        } = MockEnv::acquire(&label).await;
        let _capture = test_capture::CaptureGuard::new();
        let list_mock = mock_additive_status(&mut server, status, body, 1).await;
        let base = dir.project_dir("Cordelia");
        seed_project_dir(&dir, "Cordelia", "configs", &[("user.json", b"mine")]);
        std::fs::write(base.join("configs/server.json"), b"old").unwrap();

        let state = state_with_folders(&server.url(), &["mods"], &["configs"]);
        let report = download_additive_files("Cordelia".to_string(), &state)
            .await
            .expect("ошибка списка не должна ломать запуск");

        assert_eq!(report.total, 0);
        assert_eq!(
            std::fs::read(base.join("configs/user.json")).unwrap(),
            b"mine"
        );
        assert_eq!(
            std::fs::read(base.join("configs/server.json")).unwrap(),
            b"old",
            "при ошибке списка локальные файлы не удаляются"
        );
        list_mock.assert_async().await;
        assert_launch_finished("additive.list");
        assert_launch_finished("additive.download");
    }
}

#[tokio::test]
async fn download_additive_files_download_error_keeps_local_files() {
    let MockEnv {
        dir, mut server, ..
    } = MockEnv::acquire("additive_download_error").await;
    let _capture = test_capture::CaptureGuard::new();
    let fresh = b"fresh".to_vec();
    let list_mock = mock_additive_list(&mut server, &[("configs/a.json", &sha1_hex(&fresh))]).await;
    let failed_download = server
        .mock("POST", "/v1/launcher/files/download")
        .expect_at_least(1)
        .with_status(500)
        .with_body("boom")
        .create_async()
        .await;
    let base = dir.project_dir("Cordelia");
    seed_project_dir(&dir, "Cordelia", "configs", &[("user.json", b"mine")]);
    std::fs::write(base.join("configs/a.json"), b"stale").unwrap();

    let state = state_with_folders(&server.url(), &["mods"], &["configs"]);
    let result = download_additive_files("Cordelia".to_string(), &state).await;

    assert!(result.is_err(), "ошибка загрузки должна прерывать синк");
    assert_eq!(
        std::fs::read(base.join("configs/a.json")).unwrap(),
        b"stale",
        "недокачанный файл не должен затираться"
    );
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine",
        "ошибка загрузки не удаляет пользовательские файлы"
    );
    list_mock.assert_async().await;
    failed_download.assert_async().await;
    assert_launch_finished("additive.list");
    assert_launch_failed("additive.download");
}

#[tokio::test]
async fn sync_cleanup_never_touches_additive_folders() {
    let MockEnv {
        dir, mut server, ..
    } = MockEnv::acquire("additive_sync_cleanup").await;
    let mod_jar = b"mod jar".to_vec();
    let list_mock = mock_sync_page(
        &mut server,
        0,
        json!({"mods/a.jar": sha1_hex(&mod_jar)}),
        Some("1"),
    )
    .await;
    let base = dir.project_dir("Cordelia");
    seed_project_dir(&dir, "Cordelia", "configs", &[("user.json", b"mine")]);
    std::fs::create_dir_all(base.join("mods")).unwrap();
    std::fs::write(base.join("mods/a.jar"), &mod_jar).unwrap();
    std::fs::write(base.join("mods/extra.jar"), b"extra").unwrap();
    std::fs::write(base.join("configs/server.json"), b"server config").unwrap();

    let state = state_with_folders(&server.url(), &["mods"], &["configs"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("строгая синхронизация syncFolders");

    assert!(
        !base.join("mods/extra.jar").exists(),
        "лишний файл в syncFolders удаляется"
    );
    assert_eq!(
        std::fs::read(base.join("configs/user.json")).unwrap(),
        b"mine",
        "очистка syncFolders не удаляет файлы в additiveFolders"
    );
    assert_eq!(
        std::fs::read(base.join("configs/server.json")).unwrap(),
        b"server config",
        "очистка syncFolders не удаляет серверные файлы additiveFolders"
    );
    list_mock.assert_async().await;
}
