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
mod exit_reason_tests {
    use super::exit_reason;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    fn buffer(lines: &[&str]) -> Mutex<VecDeque<String>> {
        Mutex::new(lines.iter().map(|line| line.to_string()).collect())
    }

    #[test]
    fn exit_reason_flags_out_of_memory_with_hint() {
        let log = buffer(&[
            "[15:55:17] [Worker-Main-12/WARN]: Worker-Main-12 died",
            "java.lang.OutOfMemoryError: Java heap space",
        ]);

        let reason = exit_reason(&log).expect("причина должна быть определена");

        assert!(
            reason.contains("памяти"),
            "причина должна указывать на память: {reason}"
        );
        assert!(
            reason.contains("настройках игры"),
            "причина должна содержать подсказку про настройки: {reason}"
        );
    }

    #[test]
    fn exit_reason_flags_uncaught_handler_marker() {
        let log = buffer(&[
            "Exception: java.lang.OutOfMemoryError thrown from the UncaughtExceptionHandler in thread \"IO-Worker-1\"",
        ]);

        assert!(exit_reason(&log).is_some());
    }

    #[test]
    fn exit_reason_none_for_unclassified_crash() {
        let log = buffer(&[
            "Exception in thread \"main\" java.lang.RuntimeException: unexpected exit",
            "\tat knot/net.minecraft.client.main.Main.main(Main.java:154)",
        ]);

        assert!(exit_reason(&log).is_none());
    }

    #[test]
    fn exit_reason_none_for_empty_output() {
        let log = buffer(&[]);

        assert!(exit_reason(&log).is_none());
    }
}

#[cfg(test)]
mod spawn_output_reader_tests {
    use super::spawn_output_reader;
    use std::collections::VecDeque;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
    use std::sync::{Arc, Mutex};

    const CP1251_CYRILLIC: &[u8] = &[0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2];

    fn run_reader(bytes: Vec<u8>) -> (Arc<Mutex<VecDeque<String>>>, Arc<AtomicBool>) {
        let last_output = Arc::new(Mutex::new(VecDeque::new()));
        let window_opened = Arc::new(AtomicBool::new(false));
        let handle = spawn_output_reader(
            Cursor::new(bytes),
            Arc::clone(&last_output),
            Arc::clone(&window_opened),
            false,
            "Steve".to_string(),
        );
        handle
            .join()
            .expect("поток чтения не должен завершиться паникой");
        (last_output, window_opened)
    }

    fn reader_lines(log: &Mutex<VecDeque<String>>) -> Vec<String> {
        log.lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    #[test]
    fn reader_survives_cp1251_line_between_valid_lines() {
        let mut bytes = b"Line one\n".to_vec();
        bytes.extend_from_slice(CP1251_CYRILLIC);
        bytes.extend_from_slice(b"\nLine three\n");

        let (last_output, _) = run_reader(bytes);
        let lines = reader_lines(&last_output);

        assert_eq!(
            lines.len(),
            3,
            "все три строки должны быть прочитаны: {lines:?}"
        );
        assert_eq!(lines[0], "Line one");
        assert!(
            lines[1].contains('\u{FFFD}'),
            "cp1251-кириллица конвертируется lossy: {:?}",
            lines[1]
        );
        assert_eq!(lines[2], "Line three");
    }

    #[test]
    fn reader_captures_final_line_without_trailing_newline() {
        let mut bytes = CP1251_CYRILLIC.to_vec();
        bytes.extend_from_slice(b"\nno trailing newline");

        let (last_output, _) = run_reader(bytes);
        let lines = reader_lines(&last_output);

        assert_eq!(lines.len(), 2, "строки: {lines:?}");
        assert_eq!(lines[1], "no trailing newline");
    }

    #[test]
    fn reader_drains_long_non_utf8_stream_to_the_end() {
        let total_lines = 5000;
        let mut bytes = Vec::new();
        for i in 0..total_lines {
            bytes.extend_from_slice(format!("garbage-{i}-").as_bytes());
            if i % 2 == 0 {
                bytes.extend_from_slice(CP1251_CYRILLIC);
            }
            bytes.push(b'\n');
        }
        bytes.extend_from_slice(b"OpenAL initialized\n");

        let (last_output, window_opened) = run_reader(bytes);
        let lines = reader_lines(&last_output);

        #[cfg(not(target_os = "windows"))]
        assert!(
            window_opened.load(AtomicOrdering::Relaxed),
            "маркер окна после мусора должен быть обнаружен"
        );
        #[cfg(target_os = "windows")]
        assert!(
            !window_opened.load(AtomicOrdering::Relaxed),
            "на Windows флаг окна ставит только опрос реального окна, не лог-маркеры"
        );
        assert_eq!(
            lines.len(),
            super::OUTPUT_TAIL_LIMIT,
            "хвост должен заполниться целиком: {}",
            lines.len()
        );
        assert_eq!(lines.last().map(String::as_str), Some("OpenAL initialized"));
    }
}

#[cfg(all(test, target_os = "windows"))]
mod window_detection_tests {
    use super::has_visible_game_window;
    use crate::minecraft::process::GameProcess;
    use std::time::Duration;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WS_OVERLAPPEDWINDOW,
        WS_VISIBLE,
    };

    fn game_process(game_pid: u32) -> GameProcess {
        GameProcess::new(game_pid)
    }

    fn spawn_visible_test_window() -> HWND {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!("limacina-window-detect-test"),
                WINDOW_STYLE(WS_VISIBLE.0 | WS_OVERLAPPEDWINDOW.0),
                0,
                0,
                200,
                100,
                None,
                None,
                Some(
                    GetModuleHandleW(None)
                        .expect("HINSTANCE тестового процесса")
                        .into(),
                ),
                None,
            )
            .expect("создание видимого тестового окна")
        }
    }

    #[test]
    fn visible_window_of_own_process_is_detected() {
        let window = spawn_visible_test_window();

        assert!(
            has_visible_game_window(std::process::id()),
            "видимое окно с заголовком должно находиться по pid процесса"
        );

        unsafe { DestroyWindow(window).expect("закрытие тестового окна") };
    }

    #[test]
    fn pid_without_windows_is_not_detected() {
        assert!(
            !has_visible_game_window(0),
            "у pid 0 нет окон с заголовками"
        );
    }

    #[tokio::test]
    async fn wait_for_window_ok_when_real_window_opens() {
        let window = spawn_visible_test_window();
        let process = game_process(std::process::id());

        process
            .wait_for_window(Duration::from_secs(5))
            .await
            .expect("реально открытое окно должно завершить ожидание");

        assert!(process.window_opened());
        unsafe { DestroyWindow(window).expect("закрытие тестового окна") };
    }

    #[tokio::test]
    async fn wait_for_window_times_out_gracefully_without_window() {
        let process = game_process(0);

        process
            .wait_for_window(Duration::from_millis(400))
            .await
            .expect("таймаут без окна — не ошибка, запуск продолжается");

        assert!(!process.window_opened());
    }
}

#[cfg(test)]
mod bounded_output_reader_tests {
    use super::{read_bounded_line, spawn_output_reader, OUTPUT_LINE_LIMIT};
    use std::collections::VecDeque;
    use std::io::Cursor;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    fn read_all_lines(bytes: Vec<u8>) -> Vec<(String, bool)> {
        let mut cursor = Cursor::new(bytes);
        let mut lines = Vec::new();
        loop {
            let mut buffer = Vec::new();
            let (_read, truncated) = read_bounded_line(&mut cursor, &mut buffer)
                .expect("ограниченный читатель не должен падать на Cursor");
            assert!(
                buffer.len() <= OUTPUT_LINE_LIMIT,
                "буфер строки вырос выше OUTPUT_LINE_LIMIT: {}",
                buffer.len()
            );
            if buffer.is_empty() {
                break;
            }
            let line = String::from_utf8_lossy(&buffer)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            lines.push((line, truncated));
        }
        lines
    }

    #[test]
    fn bounded_line_reader_truncates_oversized_line_and_keeps_next() {
        let mut data = vec![b'a'; 3 * 60 * 1024];
        data.push(b'\n');
        data.extend_from_slice(b"after\n");

        let lines = read_all_lines(data);

        assert_eq!(lines.len(), 2, "должны прочитаться две строки: {lines:?}");
        assert_eq!(
            lines[0].0.len(),
            OUTPUT_LINE_LIMIT,
            "длинная строка обрезается ровно до OUTPUT_LINE_LIMIT"
        );
        assert!(
            lines[0].1,
            "строка длиннее OUTPUT_LINE_LIMIT должна быть помечена как обрезанная"
        );
        assert_eq!(lines[1].0, "after", "следующая строка читается целиком");
        assert!(
            !lines[1].1,
            "короткая строка не должна помечаться как обрезанная"
        );
    }

    #[test]
    fn reader_truncates_oversized_tail_without_newline() {
        let tail = vec![b'z'; OUTPUT_LINE_LIMIT + 4096];
        let last_output = Arc::new(Mutex::new(VecDeque::new()));
        let window_opened = Arc::new(AtomicBool::new(false));
        let handle = spawn_output_reader(
            Cursor::new(tail.clone()),
            Arc::clone(&last_output),
            Arc::clone(&window_opened),
            false,
            "Steve".to_string(),
        );
        handle
            .join()
            .expect("читатель завершается на хвосте больше лимита без перевода строки");

        let lines: Vec<String> = last_output
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect();
        assert_eq!(
            lines.len(),
            1,
            "обрезанный хвост учитывается одной строкой: {lines:?}"
        );
        assert!(
            lines[0].len() <= OUTPUT_LINE_LIMIT,
            "строка в last_output не должна превышать лимит: {}",
            lines[0].len()
        );
        assert_eq!(
            lines[0],
            "z".repeat(300),
            "обрезанная строка учитывается в last_output как обычная"
        );

        let mut buffer = Vec::new();
        let mut cursor = Cursor::new(tail);
        let (_read, truncated) = read_bounded_line(&mut cursor, &mut buffer)
            .expect("хвост без перевода строки читается без ошибок");
        assert!(
            buffer.len() <= OUTPUT_LINE_LIMIT,
            "буфер не больше OUTPUT_LINE_LIMIT: {}",
            buffer.len()
        );
        assert!(truncated, "хвост длиннее лимита помечается как обрезанный");
    }
}
