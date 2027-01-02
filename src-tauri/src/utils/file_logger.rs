use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::state::launcher_config::LauncherConfig;
use crate::utils::env_info::{get_arch_label, get_current_os, unix_now_secs};

const LOGS_DIR_NAME: &str = "logs";
const RETENTION_DAYS: i64 = 30;
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

static FILE_LOG_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static SESSION_HEADER_WRITTEN: AtomicBool = AtomicBool::new(false);
static LOG_CLEANUP_DONE: AtomicBool = AtomicBool::new(false);
static OPEN_LOG_FILE: Mutex<Option<OpenLog>> = Mutex::new(None);

thread_local! {
    static LOG_WRITE_ENTERED: Cell<bool> = const { Cell::new(false) };
}

struct LogWriteGuard;

impl LogWriteGuard {
    fn enter() -> Option<Self> {
        LOG_WRITE_ENTERED.with(|entered| {
            if entered.get() {
                return None;
            }
            entered.set(true);
            Some(Self)
        })
    }
}

impl Drop for LogWriteGuard {
    fn drop(&mut self) {
        LOG_WRITE_ENTERED.with(|entered| entered.set(false));
    }
}

struct OpenLog {
    date: String,
    dir: std::path::PathBuf,
    file: std::fs::File,
    written: u64,
}

struct CivilDate {
    year: i64,
    month: u32,
    day: u32,
}

fn civil_from_days(z: i64) -> CivilDate {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    CivilDate { year, month, day }
}

fn days_from_civil(date: &CivilDate) -> i64 {
    let year = if date.month <= 2 {
        date.year - 1
    } else {
        date.year
    };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = if date.month > 2 {
        date.month - 3
    } else {
        date.month + 9
    } as i64;
    let doy = (153 * mp + 2) / 5 + date.day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn today_date() -> CivilDate {
    civil_from_days((unix_now_secs() / 86_400) as i64)
}

fn date_string(date: &CivilDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

fn timestamp_string() -> String {
    let secs = unix_now_secs();
    let date = civil_from_days((secs / 86_400) as i64);
    let rem = secs % 86_400;
    format!(
        "{} {:02}:{:02}:{:02} UTC",
        date_string(&date),
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn launcher_label() -> String {
    format!(
        "v{} {}-{}",
        env!("CARGO_PKG_VERSION"),
        get_current_os(),
        get_arch_label()
    )
}

fn logs_dir() -> Option<std::path::PathBuf> {
    let dir = LauncherConfig::resolved_launcher_path().join(LOGS_DIR_NAME);
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn cleanup_old_logs(dir: &std::path::Path) {
    let today = days_from_civil(&today_date());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(age) = log_age_days(&name, today) else {
            continue;
        };
        if age > RETENTION_DAYS {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn log_age_days(file_name: &str, today: i64) -> Option<i64> {
    let base = file_name.strip_suffix(".log")?;
    let base = base.strip_suffix(".old").unwrap_or(base);
    let (year, month, day) = parse_date(base)?;
    Some(today - days_from_civil(&CivilDate { year, month, day }))
}

fn parse_date(s: &str) -> Option<(i64, u32, u32)> {
    let mut parts = s.split('-');
    let year = parts.next()?.parse::<i64>().ok()?;
    let month = parts.next()?.parse::<u32>().ok()?;
    let day = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

fn rotate_full_log(dir: &std::path::Path, date: &str) {
    let path = dir.join(format!("{date}.log"));
    if !path.exists() {
        return;
    }
    let _ = fs::remove_file(dir.join(format!("{date}.old.log")));
    let _ = fs::rename(path, dir.join(format!("{date}.old.log")));
}

fn open_log_file(dir: &std::path::Path, date: &str) -> Option<OpenLog> {
    let path = dir.join(format!("{date}.log"));
    if fs::metadata(&path)
        .map(|meta| meta.len() > MAX_LOG_BYTES)
        .unwrap_or(false)
    {
        rotate_full_log(dir, date);
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok()?;
    let written = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    Some(OpenLog {
        date: date.to_string(),
        dir: dir.to_path_buf(),
        file,
        written,
    })
}

fn append_line(line: &str) {
    let Some(_reentry) = LogWriteGuard::enter() else {
        return;
    };
    let lock = FILE_LOG_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let date = date_string(&today_date());
    let mut cached = OPEN_LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let needs_reopen = match cached.as_ref() {
        Some(open) => open.date != date,
        None => true,
    };
    if needs_reopen {
        let Some(dir) = logs_dir() else {
            *cached = None;
            return;
        };
        if !LOG_CLEANUP_DONE.swap(true, Ordering::Relaxed) {
            cleanup_old_logs(&dir);
        }
        *cached = open_log_file(&dir, &date);
    }
    let Some(open) = cached.as_mut() else {
        return;
    };
    if open.written > 0 && open.written + (line.len() as u64) + 1 > MAX_LOG_BYTES {
        rotate_full_log(&open.dir, &open.date);
        match open_log_file(&open.dir, &open.date) {
            Some(fresh) => *open = fresh,
            None => {
                *cached = None;
                return;
            }
        }
    }
    if open.file.write_all(line.as_bytes()).is_ok() && open.file.write_all(b"\n").is_ok() {
        open.written += line.len() as u64 + 1;
    }
}

fn write_session_header() {
    if SESSION_HEADER_WRITTEN.swap(true, Ordering::Relaxed) {
        return;
    }
    let line = format!(
        "=== {} | запуск {} ===",
        launcher_label(),
        timestamp_string()
    );
    append_line(&line);
}

pub fn write_error(message: &str) {
    write_session_header();
    let line = format!(
        "[{}] [{}] {}",
        timestamp_string(),
        launcher_label(),
        message
    );
    append_line(&line);
}

pub fn write_panic(info: &std::panic::PanicHookInfo<'_>, backtrace: &str) {
    write_session_header();
    let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "неизвестная паника".to_string()
    };
    let location = match info.location() {
        Some(location) => format!(
            "{}:{}:{}",
            location.file(),
            location.line(),
            location.column()
        ),
        None => "unknown".to_string(),
    };
    let line = format!(
        "[{}] [{}] ПАНИКА: {} ({})\nстек:\n{}",
        timestamp_string(),
        launcher_label(),
        payload,
        location,
        backtrace
    );
    append_line(&line);
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *OPEN_LOG_FILE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    SESSION_HEADER_WRITTEN.store(false, Ordering::Relaxed);
    LOG_CLEANUP_DONE.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests;
