use super::super::download_sync_files;
use super::*;
use crate::launcher_server::downloader::test_support::{state_with_optional, state_with_server};
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::test_support::{
    dir_snapshot, seed_project_dir, sha1_hex, step_event_id, LauncherDirGuard, MockEnv,
};
use crate::utils::step_events::test_capture::{
    assert_launch_failed, assert_launch_finished, captured_terminals,
};
use crate::utils::step_events::StepChannel;
use mockito::{Matcher, Server};
use serde_json::json;
use tokio::sync::Mutex;

async fn mock_sync_list(server: &mut Server, mods: &[(&str, &str)]) {
    let body: HashMap<&str, &str> = mods.iter().copied().collect();
    server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body(json!(body).to_string())
        .create_async()
        .await;
}

#[cfg(unix)]
#[tokio::test]
async fn mods_clean_failure_fails_clean_step() {
    use crate::utils::step_events::test_capture;
    use crate::utils::step_events::{StepChannel, StepEvent};
    use std::os::unix::fs::PermissionsExt;

    let MockEnv { dir, mut server } = MockEnv::acquire("mods_clean_fail").await;
    let _capture = test_capture::CaptureGuard::new();

    let intact = b"intact mod".to_vec();
    mock_sync_list(&mut server, &[("mods/a.jar", &sha1_hex(&intact))]).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[("a.jar", &intact), ("extra.jar", b"stale")],
    );
    std::fs::set_permissions(&mods_dir, std::fs::Permissions::from_mode(0o500))
        .expect("каталог без права на запись");

    let state = state_with_server(&server.url(), "test-token");

    let result = download_sync_files("Cordelia".to_string(), &state).await;
    std::fs::set_permissions(&mods_dir, std::fs::Permissions::from_mode(0o755))
        .expect("восстановление прав");

    let error = result
        .err()
        .expect("ошибка удаления лишнего файла должна прерывать синхронизацию");
    assert!(
        error.to_string().contains("Не удалось удалить лишний файл"),
        "неожиданная ошибка: {error}"
    );

    let terminals: Vec<StepEvent> = test_capture::captured()
        .into_iter()
        .filter(|(channel, event)| {
            matches!(channel, StepChannel::Launch)
                && matches!(event, StepEvent::Finished { .. } | StepEvent::Failed { .. })
                && step_event_id(event) == "sync.clean"
        })
        .map(|(_, event)| event)
        .collect();
    assert_eq!(
        terminals.len(),
        1,
        "шаг очистки не должен оставаться активным после ошибки: {terminals:?}"
    );
    assert!(
        matches!(terminals.first(), Some(StepEvent::Failed { .. })),
        "ошибка очистки должна фейлить шаг: {terminals:?}"
    );
}

#[tokio::test]
async fn download_mods_empty_server_list_keeps_local_mods() {
    let MockEnv { dir, mut server } = MockEnv::acquire("mods_sync_empty_list").await;
    mock_sync_list(&mut server, &[]).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[("a.jar", b"alpha"), ("b.jar", b"beta")],
    );

    let state = state_with_server(&server.url(), "test-token");

    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация с пустым списком модов");

    assert_eq!(report.total, 0);
    assert_eq!(report.downloaded, 0);
    assert!(
        mods_dir.join("a.jar").exists() && mods_dir.join("b.jar").exists(),
        "пустой список модов от сервера не должен вычищать локальную папку mods"
    );
}

#[tokio::test]
async fn download_mods_offline_profile_skips_sync_and_keeps_local_mods() {
    let dir = LauncherDirGuard::acquire("mods_sync_offline").await;
    let mods_dir = seed_project_dir(&dir, "Cordelia", "mods", &[("a.jar", b"alpha")]);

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
        .expect("синхронизация одиночного профиля");

    assert_eq!(report.total, 0);
    assert_eq!(report.downloaded, 0);
    assert!(
        mods_dir.join("a.jar").exists(),
        "у одиночного профиля нет списка модов — локальные файлы должны остаться"
    );
}

#[tokio::test]
async fn download_mods_removes_local_mods_missing_from_server_list() {
    let MockEnv { dir, mut server } = MockEnv::acquire("mods_sync_extra_cleanup").await;

    let intact = b"intact mod".to_vec();
    mock_sync_list(&mut server, &[("mods/a.jar", &sha1_hex(&intact))]).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[("a.jar", &intact), ("extra.jar", b"stale")],
    );

    let state = state_with_server(&server.url(), "test-token");

    let report = download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синхронизация модов");

    assert_eq!(report.total, 1);
    assert_eq!(report.downloaded, 0);
    assert!(
        mods_dir.join("a.jar").exists(),
        "мод с сервера должен остаться"
    );
    assert!(
        !mods_dir.join("extra.jar").exists(),
        "при непустом списке лишний локальный мод должен удаляться как раньше"
    );
}

async fn mock_optional_list(server: &mut Server, mods: &[(&str, &str)]) {
    let body: HashMap<&str, &str> = mods.iter().copied().collect();
    server
        .mock("GET", "/v1/launcher/files/optional-mods")
        .with_status(200)
        .with_body(json!(body).to_string())
        .create_async()
        .await;
}

async fn optional_download_mock(
    server: &mut Server,
    key: &str,
    status: usize,
    body: &[u8],
    expect_hits: usize,
) -> mockito::Mock {
    server
        .mock("POST", "/v1/launcher/files/download")
        .match_body(Matcher::PartialJsonString(json!({"url": key}).to_string()))
        .match_header("authorization", "Bearer test-token")
        .expect(expect_hits)
        .with_status(status)
        .with_body(body)
        .create_async()
        .await
}

#[tokio::test]
async fn optional_sync_downloads_enabled_mod_missing_everywhere() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_download").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let opt = b"optional jar".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(&mut server, &[("optional-mods/opt.jar", &sha1_hex(&opt))]).await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/opt.jar", 200, &opt, 1).await;

    let mods_dir = seed_project_dir(&dir, "Cordelia", "mods", &[("base.jar", &base)]);

    let state = state_with_optional(&server.url(), "test-token", &["optional-mods/opt.jar"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк необязательных модов при запуске");

    assert_eq!(
        std::fs::read(mods_dir.join("opt.jar")).expect("файл opt.jar в mods"),
        opt,
        "включённый мод должен быть скачан в mods с проверкой sha1"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("base.jar")).expect("файл base.jar в mods"),
        base,
        "обязательный мод должен остаться на месте"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_moves_cached_enabled_mod_without_download() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_cache_hit").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let opt = b"optional jar".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(&mut server, &[("optional-mods/opt.jar", &sha1_hex(&opt))]).await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/opt.jar", 200, &opt, 0).await;

    let mods_dir = seed_project_dir(&dir, "Cordelia", "mods", &[("base.jar", &base)]);
    let cache_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "optional-mods-cache",
        &[("opt.jar", &opt)],
    );

    let state = state_with_optional(&server.url(), "test-token", &["optional-mods/opt.jar"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк необязательных модов из кеша");

    assert_eq!(
        std::fs::read(mods_dir.join("opt.jar")).expect("файл opt.jar в mods"),
        opt,
        "включённый мод должен перемещаться из кеша в mods без сети"
    );
    assert!(
        !cache_dir.join("opt.jar").exists(),
        "файл должен исчезнуть из кеша после перемещения"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("base.jar")).expect("файл base.jar в mods"),
        base,
        "обязательный мод должен остаться на месте"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_moves_disabled_mod_from_mods_to_cache() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_disable").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let opt = b"optional jar".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(&mut server, &[("optional-mods/opt.jar", &sha1_hex(&opt))]).await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/opt.jar", 200, &opt, 0).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[("base.jar", &base), ("opt.jar", &opt)],
    );

    let state = state_with_optional(&server.url(), "test-token", &[]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк необязательных модов при выключенном выборе");

    assert!(
        !mods_dir.join("opt.jar").exists(),
        "выключенный мод должен исчезнуть из mods"
    );
    assert_eq!(
        std::fs::read(
            dir.project_dir("Cordelia")
                .join("optional-mods-cache/opt.jar")
        )
        .expect("файл opt.jar в кеше"),
        opt,
        "выключенный мод должен переехать в кеш без перекачки"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("base.jar")).expect("файл base.jar в mods"),
        base,
        "обязательные моды не должны быть задеты"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_redownloads_enabled_mod_with_stale_hash() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_stale_hash").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let fresh_opt = b"optional jar v2".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(
        &mut server,
        &[("optional-mods/opt.jar", &sha1_hex(&fresh_opt))],
    )
    .await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/opt.jar", 200, &fresh_opt, 1).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[("base.jar", &base), ("opt.jar", b"optional jar v1")],
    );

    let state = state_with_optional(&server.url(), "test-token", &["optional-mods/opt.jar"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк необязательных модов со сменой хеша");

    assert_eq!(
        std::fs::read(mods_dir.join("opt.jar")).expect("файл opt.jar в mods"),
        fresh_opt,
        "мод со старым хешем должен быть перекачан до версии сервера"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("base.jar")).expect("файл base.jar в mods"),
        base,
        "обязательный мод должен остаться на месте"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_failure_does_not_break_launch_or_cleanup() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_failure").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let opt = b"optional jar".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(&mut server, &[("optional-mods/opt.jar", &sha1_hex(&opt))]).await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/opt.jar", 500, b"boom", 1).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[("base.jar", &base), ("extra.jar", b"stale")],
    );

    let state = state_with_optional(&server.url(), "test-token", &["optional-mods/opt.jar"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("сбой синка необязательных модов не должен прерывать запуск");

    assert!(
        !mods_dir.join("opt.jar").exists(),
        "нескачанный необязательный мод не должен появиться в mods"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("base.jar")).expect("файл base.jar в mods"),
        base,
        "обязательные моды должны остаться на месте при сбое синка"
    );
    assert!(
        !mods_dir.join("extra.jar").exists(),
        "sync.clean должен отработать несмотря на сбой синка необязательных"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_failed("mods.optional.download");
    assert_launch_finished("sync.clean");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_empty_list_is_noop() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_empty").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let cached = b"cached optional".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(&mut server, &[]).await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/opt.jar", 200, &cached, 0).await;

    let mods_dir = seed_project_dir(&dir, "Cordelia", "mods", &[("base.jar", &base)]);
    let cache_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "optional-mods-cache",
        &[("opt.jar", &cached)],
    );
    let mods_before = dir_snapshot(&mods_dir);
    let cache_before = dir_snapshot(&cache_dir);

    let state = state_with_optional(&server.url(), "test-token", &["optional-mods/opt.jar"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк с пустым списком необязательных");

    assert_eq!(
        dir_snapshot(&mods_dir),
        mods_before,
        "пустой список не должен менять содержимое mods байт-в-байт"
    );
    assert_eq!(
        dir_snapshot(&cache_dir),
        cache_before,
        "пустой список не должен менять содержимое кеша байт-в-байт"
    );

    assert_launch_finished("mods.optional.list");
    assert!(
        captured_terminals("mods.optional.download", Some(StepChannel::Launch)).is_empty(),
        "пустой список не должен открывать шаг синка необязательных: {:?}",
        captured_terminals("mods.optional.download", Some(StepChannel::Launch))
    );
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_purges_mod_missing_from_nonempty_server_list() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_purge_gone").await;
    let _capture = test_capture::CaptureGuard::new();

    let base = b"base jar".to_vec();
    let keep = b"kept optional".to_vec();

    mock_sync_list(&mut server, &[("mods/base.jar", &sha1_hex(&base))]).await;
    mock_optional_list(&mut server, &[("optional-mods/keep.jar", &sha1_hex(&keep))]).await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/keep.jar", 200, &keep, 0).await;

    let mods_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "mods",
        &[
            ("base.jar", &base),
            ("keep.jar", &keep),
            ("gone.jar", b"gone"),
        ],
    );
    let cache_dir = seed_project_dir(
        &dir,
        "Cordelia",
        "optional-mods-cache",
        &[("gone.jar", b"gone copy")],
    );

    let state = state_with_optional(
        &server.url(),
        "test-token",
        &["optional-mods/keep.jar", "optional-mods/gone.jar"],
    );
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк после исчезновения мода с сервера");

    assert!(
        !mods_dir.join("gone.jar").exists(),
        "мод, исчезнувший с сервера, должен исчезнуть из mods"
    );
    assert!(
        !cache_dir.join("gone.jar").exists(),
        "копия исчезнувшего мода должна быть вычищена из кеша"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("keep.jar")).expect("файл keep.jar в mods"),
        keep,
        "включённый мод, оставшийся на сервере, должен остаться в mods"
    );
    assert_eq!(
        std::fs::read(mods_dir.join("base.jar")).expect("файл base.jar в mods"),
        base,
        "обязательные моды не должны быть задеты"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_name_conflict_keeps_mandatory_mod() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_name_conflict").await;
    let _capture = test_capture::CaptureGuard::new();

    let mandatory = b"mandatory clash".to_vec();
    let optional = b"optional clash".to_vec();

    mock_sync_list(&mut server, &[("mods/clash.jar", &sha1_hex(&mandatory))]).await;
    mock_optional_list(
        &mut server,
        &[("optional-mods/clash.jar", &sha1_hex(&optional))],
    )
    .await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/clash.jar", 200, &optional, 0).await;

    let mods_dir = seed_project_dir(&dir, "Cordelia", "mods", &[("clash.jar", &mandatory)]);

    let state = state_with_optional(&server.url(), "test-token", &["optional-mods/clash.jar"]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк при конфликте имён с обязательным модом");

    assert_eq!(
        std::fs::read(mods_dir.join("clash.jar")).expect("файл clash.jar в mods"),
        mandatory,
        "обязательный мод должен выиграть конфликт имён: хеш основного списка"
    );
    assert!(
        !dir.project_dir("Cordelia")
            .join("optional-mods-cache/clash.jar")
            .exists(),
        "конфликтный файл не должен прятаться в кеш вместо обязательного"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}

#[tokio::test]
async fn optional_sync_name_conflict_keeps_mandatory_mod_when_disabled() {
    use crate::utils::step_events::test_capture;

    let MockEnv { dir, mut server } = MockEnv::acquire("optional_sync_conflict_disabled").await;
    let _capture = test_capture::CaptureGuard::new();

    let mandatory = b"mandatory clash".to_vec();
    let optional = b"optional clash".to_vec();

    mock_sync_list(&mut server, &[("mods/clash.jar", &sha1_hex(&mandatory))]).await;
    mock_optional_list(
        &mut server,
        &[("optional-mods/clash.jar", &sha1_hex(&optional))],
    )
    .await;
    let opt_download =
        optional_download_mock(&mut server, "optional-mods/clash.jar", 200, &optional, 0).await;

    let mods_dir = seed_project_dir(&dir, "Cordelia", "mods", &[("clash.jar", &mandatory)]);

    let state = state_with_optional(&server.url(), "test-token", &[]);
    download_sync_files("Cordelia".to_string(), &state)
        .await
        .expect("синк при выключенном необязательном моде с конфликтом имён");

    assert_eq!(
        std::fs::read(mods_dir.join("clash.jar")).expect("файл clash.jar в mods"),
        mandatory,
        "выключенный конфликтный необязательный мод не должен перемещать обязательный в кеш"
    );
    assert!(
        !dir.project_dir("Cordelia")
            .join("optional-mods-cache/clash.jar")
            .exists(),
        "обязательный мод не должен оказаться в кеше необязательных"
    );

    assert_launch_finished("mods.optional.list");
    assert_launch_finished("mods.optional.download");
    opt_download.assert_async().await;
}
