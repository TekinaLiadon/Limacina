use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::AtomicBool;
#[cfg(not(target_os = "windows"))]
use std::sync::atomic::Ordering as AtomicOrdering;
use std::sync::{Arc, Mutex as StdMutex};
use std::thread;

#[cfg(not(target_os = "windows"))]
use crate::log_info;
use crate::utils::logger_utils::send_game_output;

#[cfg(not(target_os = "windows"))]
const WINDOW_OPEN_MARKERS: &[&str] = &[
    "Reloading ResourceManager",
    "Sound engine started",
    "OpenAL initialized",
    "Backend library: LWJGL",
    "LWJGL Version:",
];

pub(super) const OUTPUT_TAIL_LIMIT: usize = 20;
const OUTPUT_LINE_LIMIT: usize = 64 * 1024;
pub(super) const ERROR_TAIL_LINES: usize = 5;

pub(super) const OUT_OF_MEMORY_MARKER: &str = "OutOfMemoryError";
const OUT_OF_MEMORY_REASON: &str =
    "Недостаточно выделенной памяти (OutOfMemoryError). Увеличьте максимум памяти в настройках игры";

pub(super) fn exit_reason(last_output: &StdMutex<VecDeque<String>>) -> Option<String> {
    let log = last_output.lock().unwrap_or_else(|e| e.into_inner());
    if log.iter().any(|line| line.contains(OUT_OF_MEMORY_MARKER)) {
        return Some(OUT_OF_MEMORY_REASON.to_string());
    }
    None
}

pub(super) fn panic_payload_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "неизвестная паника".to_string()
    }
}

#[cfg(not(target_os = "windows"))]
pub(super) fn is_window_open_marker(line: &str) -> bool {
    WINDOW_OPEN_MARKERS
        .iter()
        .any(|marker| line.contains(marker))
}

#[cfg(target_os = "windows")]
pub(super) fn has_visible_game_window(game_pid: u32) -> bool {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct WindowProbe {
        pid: u32,
        found: bool,
    }

    unsafe extern "system" fn probe_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let probe = &mut *(lparam.0 as *mut WindowProbe);
        let mut window_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut window_pid));
        if window_pid == probe.pid
            && IsWindowVisible(hwnd).as_bool()
            && GetWindowTextLengthW(hwnd) > 0
        {
            probe.found = true;
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut probe = WindowProbe {
        pid: game_pid,
        found: false,
    };
    unsafe {
        let _ = EnumWindows(
            Some(probe_window),
            LPARAM(&mut probe as *mut WindowProbe as isize),
        );
    }
    probe.found
}

pub(super) fn track_output(last_output: &StdMutex<VecDeque<String>>, line: &str) {
    let truncated: String = line.chars().take(300).collect();
    let mut log = last_output.lock().unwrap_or_else(|e| e.into_inner());
    if log.len() >= OUTPUT_TAIL_LIMIT {
        log.pop_front();
    }
    log.push_back(truncated);
}

fn read_bounded_line(
    reader: &mut impl BufRead,
    buffer: &mut Vec<u8>,
) -> std::io::Result<(usize, bool)> {
    let mut total = 0usize;
    let mut truncated = false;
    loop {
        let available = match reader.fill_buf() {
            Ok(chunk) => chunk,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if available.is_empty() {
            break;
        }
        let newline_index = available.iter().position(|&byte| byte == b'\n');
        let content_len = newline_index.unwrap_or(available.len());
        let consume_len = newline_index.map_or(available.len(), |index| index + 1);
        let remaining = OUTPUT_LINE_LIMIT.saturating_sub(buffer.len());
        if content_len > remaining {
            buffer.extend_from_slice(&available[..remaining]);
            total += remaining;
            truncated = true;
        } else {
            buffer.extend_from_slice(&available[..content_len]);
            total += content_len;
            if newline_index.is_some() && buffer.len() < OUTPUT_LINE_LIMIT {
                buffer.push(b'\n');
                total += 1;
            }
        }
        reader.consume(consume_len);
        if newline_index.is_some() {
            break;
        }
    }
    Ok((total, truncated))
}

#[cfg_attr(target_os = "windows", allow(unused_variables))]
pub(super) fn spawn_output_reader(
    stream: impl Read + Send + 'static,
    last_output: Arc<StdMutex<VecDeque<String>>>,
    window_opened: Arc<AtomicBool>,
    is_error: bool,
    username: String,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match read_bounded_line(&mut reader, &mut buffer) {
                Ok((0, _)) => break,
                Ok(_) => {}
                Err(_) if buffer.is_empty() => break,
                Err(_) => {}
            }
            let lossy = String::from_utf8_lossy(&buffer);
            let line = lossy.trim_end_matches(['\r', '\n']);
            send_game_output(format!("[MC|{username}] {line}"), is_error, &username);
            track_output(&last_output, line);
            #[cfg(not(target_os = "windows"))]
            if !window_opened.load(AtomicOrdering::Relaxed) && is_window_open_marker(line) {
                log_info!("Обнаружено открытие окна игры ({username})");
                window_opened.store(true, AtomicOrdering::Relaxed);
            }
        }
    })
}

#[cfg(test)]
mod tests;
