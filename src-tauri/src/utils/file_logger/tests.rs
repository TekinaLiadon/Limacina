use super::{
    civil_from_days, days_from_civil, parse_date, CivilDate, MAX_LOG_BYTES, RETENTION_DAYS,
};
use crate::test_support::LauncherDirGuard;

#[test]
fn civil_date_roundtrip() {
    for days in [-25567i64, 0, 1, 19_900, 20_624] {
        let date = civil_from_days(days);
        assert_eq!(days_from_civil(&date), days);
    }
    let epoch = civil_from_days(0);
    assert_eq!((epoch.year, epoch.month, epoch.day), (1970, 1, 1));
}

#[test]
fn date_string_pads() {
    let date = CivilDate {
        year: 2026,
        month: 9,
        day: 5,
    };
    assert_eq!(super::date_string(&date), "2026-09-05");
}

#[test]
fn parse_date_rejects_garbage() {
    assert_eq!(parse_date("2026-09-15"), Some((2026, 9, 15)));
    assert_eq!(parse_date("not-a-date"), None);
    assert_eq!(parse_date("2026-13-15"), None);
    assert_eq!(parse_date("0.log"), None);
}

#[test]
fn log_age_parses_rotated_names() {
    let today = days_from_civil(&super::today_date());
    assert_eq!(
        super::log_age_days("1999-01-01.log", today),
        Some(
            today
                - days_from_civil(&CivilDate {
                    year: 1999,
                    month: 1,
                    day: 1
                })
        )
    );
    assert_eq!(
        super::log_age_days("1999-01-01.old.log", today),
        super::log_age_days("1999-01-01.log", today),
        "ротированный файл считается по той же дате"
    );
    assert_eq!(super::log_age_days("random.txt", today), None);
    assert_eq!(super::log_age_days("1999-01-01", today), None);
}

#[tokio::test]
async fn oversized_daily_log_rotates_on_open() {
    let guard = LauncherDirGuard::acquire("file_log_oversize").await;
    super::reset_for_tests();
    let logs_dir = guard.root().join("logs");
    std::fs::create_dir_all(&logs_dir).expect("создание каталога логов");
    let today = super::date_string(&super::today_date());
    let oversized = vec![b'x'; (MAX_LOG_BYTES + 16) as usize];
    std::fs::write(logs_dir.join(format!("{today}.log")), &oversized)
        .expect("запись раздутого лога");

    super::append_line("ротация-при-открытии");

    let rotated_path = logs_dir.join(format!("{today}.old.log"));
    assert_eq!(
        std::fs::metadata(&rotated_path)
            .expect("ротированный файл существует")
            .len(),
        oversized.len() as u64,
    );
    let fresh = std::fs::read_to_string(logs_dir.join(format!("{today}.log")))
        .expect("свежий лог существует");
    assert!(fresh.contains("ротация-при-открытии"));
    assert!(
        !fresh.contains("xxxx"),
        "раздутое содержимое не попадает в свежий файл"
    );
}

#[tokio::test]
async fn append_rotates_when_cap_reached_mid_session() {
    let guard = LauncherDirGuard::acquire("file_log_cap").await;
    super::reset_for_tests();
    let logs_dir = guard.root().join("logs");
    let today = super::date_string(&super::today_date());

    super::append_line("cap-первая");

    {
        let file_lock = super::FILE_LOG_LOCK.get_or_init(|| std::sync::Mutex::new(()));
        let _io_guard = file_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cached = super::OPEN_LOG_FILE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(open) = cached.as_mut() {
            open.written = MAX_LOG_BYTES;
        }
    }

    super::append_line("cap-вторая");

    let rotated = std::fs::read_to_string(logs_dir.join(format!("{today}.old.log")))
        .expect("ротированный лог существует");
    assert!(rotated.contains("cap-первая"));
    assert!(
        !rotated.contains("cap-вторая"),
        "строка после переполнения не попадает в старый файл"
    );
    let fresh = std::fs::read_to_string(logs_dir.join(format!("{today}.log")))
        .expect("свежий лог существует");
    assert!(fresh.contains("cap-вторая"));
}

#[tokio::test]
async fn append_line_skips_reentrant_call() {
    let guard = LauncherDirGuard::acquire("file_log_reentrant").await;
    super::reset_for_tests();
    let logs_dir = guard.root().join("logs");

    {
        let _reentry = super::LogWriteGuard::enter().expect("первый вход в запись лога");
        super::append_line("рекурсивный-вызов");
    }

    assert!(
        !logs_dir.exists(),
        "рекурсивный вызов не создаёт лог и не должен зависать на блокировке"
    );

    super::append_line("обычный-вызов");
    let today = super::date_string(&super::today_date());
    let fresh = std::fs::read_to_string(logs_dir.join(format!("{today}.log")))
        .expect("свежий лог существует");
    assert!(fresh.contains("обычный-вызов"));
}

#[tokio::test]
async fn retention_removes_stale_logs_including_rotated() {
    let guard = LauncherDirGuard::acquire("file_log_retention").await;
    let logs_dir = guard.root().join("logs");
    std::fs::create_dir_all(&logs_dir).expect("создание каталога логов");
    let today = days_from_civil(&super::today_date());
    let stale = super::date_string(&civil_from_days(today - RETENTION_DAYS - 10));
    let fresh = super::date_string(&civil_from_days(today));
    std::fs::write(logs_dir.join(format!("{stale}.log")), "старый").expect("запись лога");
    std::fs::write(
        logs_dir.join(format!("{stale}.old.log")),
        "старый ротированный",
    )
    .expect("запись ротированного лога");
    std::fs::write(logs_dir.join(format!("{fresh}.log")), "свежий").expect("запись лога");

    super::cleanup_old_logs(&logs_dir);

    assert!(!logs_dir.join(format!("{stale}.log")).exists());
    assert!(
        !logs_dir.join(format!("{stale}.old.log")).exists(),
        "ротированный файл удаляется по тому же ретеншену"
    );
    assert!(logs_dir.join(format!("{fresh}.log")).exists());
}
