use super::{
    drain_startup_logs, send_game_output, send_log, set_game_output_enabled, ConsolePayload,
    LOG_BUFFER_LIMIT,
};
use std::sync::Mutex as StdMutex;

static PAYLOAD_TEST_LOCK: StdMutex<()> = StdMutex::new(());

fn payload_with<'a>(drained: &'a [ConsolePayload], marker: &str) -> Option<&'a ConsolePayload> {
    drained.iter().find(|payload| payload.line.contains(marker))
}

#[test]
fn game_output_carries_session_and_launcher_log_does_not() {
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_game_output_enabled(true);

    send_game_output(
        "[MC|Steve] session-payload-game-marker".to_string(),
        false,
        "Steve",
    );
    send_log("session-payload-launcher-marker".to_string(), false);

    let drained = drain_startup_logs();
    let game = payload_with(&drained, "session-payload-game-marker")
        .expect("строка игры попадает в буфер");
    assert_eq!(game.session.as_deref(), Some("Steve"));

    let launcher = payload_with(&drained, "session-payload-launcher-marker")
        .expect("лог лаунчера попадает в буфер");
    assert_eq!(
        launcher.session, None,
        "собственные логи лаунчера не привязаны к сессии"
    );

    set_game_output_enabled(false);
}

#[test]
fn disabled_game_output_skips_payload_entirely() {
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_game_output_enabled(false);

    send_game_output(
        "[MC|Steve] session-payload-hidden-marker".to_string(),
        true,
        "Steve",
    );
    send_log("session-payload-visible-marker".to_string(), false);

    let drained = drain_startup_logs();
    assert!(
        payload_with(&drained, "session-payload-hidden-marker").is_none(),
        "выключенный стриминг игры не пишет в буфер"
    );
    assert!(payload_with(&drained, "session-payload-visible-marker").is_some());
}

#[test]
fn logs_buffered_before_init_logger() {
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    send_log("early-before-init-marker".to_string(), false);

    let drained = drain_startup_logs();
    assert!(
        payload_with(&drained, "early-before-init-marker").is_some(),
        "логи до init_logger не теряются"
    );
}

#[tokio::test]
async fn send_log_masks_registered_server_url_in_file_log() {
    let dir = crate::test_support::LauncherDirGuard::acquire("log_redaction").await;
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::utils::file_logger::reset_for_tests();
    crate::utils::tauri_err::remember_server_url("http://10.6.6.6:8080");

    send_log(
        "лог-redaction-marker http://10.6.6.6:8080/v1/launcher/files/list".to_string(),
        true,
    );

    let logs_dir = dir.root().join("logs");
    let mut written = String::new();
    for entry in std::fs::read_dir(&logs_dir).expect("каталог логов") {
        let path = entry.expect("запись логов").path();
        if path.extension().is_some_and(|ext| ext == "log") {
            written.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
        }
    }

    assert!(
        written.contains("лог-redaction-marker <адрес сервера>/v1/launcher/files/list"),
        "адрес проекта должен маскироваться в файловом логе: {written}"
    );
    assert!(
        !written.contains("10.6.6.6"),
        "адрес проекта не должен попадать в файловый лог: {written}"
    );
}

#[test]
fn startup_buffer_keys_streams_by_session() {
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_game_output_enabled(true);

    for i in 0..(LOG_BUFFER_LIMIT + 50) {
        send_log(format!("launcher-overflow-{i}"), false);
    }
    send_game_output("session-buffer-keep-marker".to_string(), false, "Steve");

    let drained = drain_startup_logs();
    assert!(
        payload_with(&drained, "session-buffer-keep-marker").is_some(),
        "переполнение стрима лаунчера не вытесняет стрим сессии"
    );
    assert_eq!(
        drained
            .iter()
            .filter(|payload| payload.line.contains("launcher-overflow-"))
            .count(),
        LOG_BUFFER_LIMIT,
        "стрим лаунчера капится независимо"
    );
    set_game_output_enabled(false);
}

#[test]
fn startup_buffer_caps_each_session_independently() {
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_game_output_enabled(true);

    for i in 0..(LOG_BUFFER_LIMIT + 50) {
        send_game_output(format!("steve-overflow-{i}"), false, "Steve");
        send_game_output(format!("alex-overflow-{i}"), false, "Alex");
    }

    let drained = drain_startup_logs();
    assert_eq!(
        drained
            .iter()
            .filter(|payload| payload.line.contains("steve-overflow-"))
            .count(),
        LOG_BUFFER_LIMIT,
        "стрим Steve капится независимо"
    );
    assert_eq!(
        drained
            .iter()
            .filter(|payload| payload.line.contains("alex-overflow-"))
            .count(),
        LOG_BUFFER_LIMIT,
        "стрим Alex капится независимо"
    );
    assert!(
        !drained
            .iter()
            .any(|payload| payload.line == "steve-overflow-0"),
        "самая старая строка сессии вытеснена"
    );
    set_game_output_enabled(false);
}

#[test]
fn startup_buffer_caps_and_drops_oldest() {
    let _guard = PAYLOAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let total = LOG_BUFFER_LIMIT + 50;
    for i in 0..total {
        send_log(format!("buffer-cap-{i}"), false);
    }

    let drained = drain_startup_logs();
    assert_eq!(drained.len(), LOG_BUFFER_LIMIT, "буфер не превышает лимит");
    assert!(
        !drained
            .iter()
            .any(|payload| payload.line.contains("buffer-cap-0")),
        "самая старая строка вытеснена из буфера"
    );
    assert!(
        drained
            .iter()
            .any(|payload| payload.line.contains("buffer-cap-")),
        "свежие строки остаются в буфере"
    );
}
