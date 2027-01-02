use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

static GLOBAL_APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

const LOG_BUFFER_LIMIT: usize = 500;

static LOG_BUFFER: OnceLock<Mutex<BTreeMap<Option<String>, VecDeque<ConsolePayload>>>> =
    OnceLock::new();
static CONSOLE_EMIT_ENABLED: AtomicBool = AtomicBool::new(true);
static GAME_OUTPUT_ENABLED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsolePayload {
    pub line: String,
    pub is_error: bool,
    pub session: Option<String>,
}

pub fn init_logger(app: AppHandle) {
    let _ = GLOBAL_APP_HANDLE.set(app);
}

fn log_buffer() -> &'static Mutex<BTreeMap<Option<String>, VecDeque<ConsolePayload>>> {
    LOG_BUFFER.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub fn global_app_handle() -> Option<&'static AppHandle> {
    GLOBAL_APP_HANDLE.get()
}

pub fn set_console_emit_enabled(enabled: bool) {
    CONSOLE_EMIT_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn set_game_output_enabled(enabled: bool) {
    GAME_OUTPUT_ENABLED.store(enabled, Ordering::Relaxed);
}

fn send_log_payload(payload: ConsolePayload) {
    let payload = ConsolePayload {
        line: crate::utils::tauri_err::redact_known_server_urls(payload.line),
        ..payload
    };
    if payload.is_error {
        let _ = writeln!(std::io::stderr(), "[ERR] {}", payload.line);
        crate::utils::file_logger::write_error(&payload.line);
    } else {
        let _ = writeln!(std::io::stdout(), "[LOG] {}", payload.line);
    }

    if CONSOLE_EMIT_ENABLED.load(Ordering::Relaxed) {
        if let Some(app) = GLOBAL_APP_HANDLE.get() {
            let _ = app.emit("game-console", &payload);
        }
    }

    if let Ok(mut buf) = log_buffer().lock() {
        let stream = buf.entry(payload.session.clone()).or_default();
        if stream.len() >= LOG_BUFFER_LIMIT {
            stream.pop_front();
        }
        stream.push_back(payload);
    }
}

pub fn send_log(msg: String, is_error: bool) {
    send_log_payload(ConsolePayload {
        line: msg,
        is_error,
        session: None,
    });
}

pub fn send_game_output(msg: String, is_error: bool, session: &str) {
    if !GAME_OUTPUT_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    send_log_payload(ConsolePayload {
        line: msg,
        is_error,
        session: Some(session.to_string()),
    });
}

pub fn drain_startup_logs() -> Vec<ConsolePayload> {
    log_buffer()
        .lock()
        .ok()
        .map(|mut buf| {
            buf.values_mut()
                .flat_map(|stream| stream.drain(..))
                .collect()
        })
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_startup_logs() -> Vec<ConsolePayload> {
    drain_startup_logs()
}

#[tauri::command]
pub fn send_frontend_log(line: String, is_error: bool) {
    send_log(line, is_error);
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logger_utils::send_log(format!($($arg)*), false)
    };
}

#[macro_export]
macro_rules! log_err {
    ($($arg:tt)*) => {
        $crate::logger_utils::send_log(format!($($arg)*), true)
    };
}

#[cfg(test)]
mod tests;
