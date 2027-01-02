use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context, Result};

use crate::log_err;

const PROFILE_PREFIX: &str = "/sessionserver/session/minecraft/profile/";
const TEXTURE_PATH: &str = "/textures/skin.png";
const PRIVILEGES_PATH: &str = "/privileges";
const BLOCKLIST_PATH: &str = "/privacy/blocklist";
const NOT_FOUND_BODY: &[u8] = br#"{"error":"NotFoundException","errorMessage":"Not found"}"#;
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const MAX_CONNECTIONS: usize = 32;
const REQUEST_DEADLINE: Duration = Duration::from_secs(5);
const WRITE_TIMEOUT: Duration = Duration::from_secs(3);

type Skin = Option<(Vec<u8>, Option<String>)>;

struct SkinState {
    skin: Skin,
    uuid: String,
    username: String,
    base_url: String,
}

pub struct SkinServer {
    url: String,
    shutdown: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl SkinServer {
    pub fn start(skin: Skin, uuid: String, username: String) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .context("Не удалось занять порт для локального Yggdrasil-шима")?;
        listener
            .set_nonblocking(true)
            .context("Не удалось подготовить локальный Yggdrasil-шим")?;
        let port = listener.local_addr()?.port();
        let url = format!("http://127.0.0.1:{port}");
        let state = Arc::new(SkinState {
            skin,
            uuid: normalize_uuid(&uuid),
            username,
            base_url: url.clone(),
        });
        let shutdown = Arc::new(AtomicBool::new(false));
        let worker_shutdown = Arc::clone(&shutdown);
        let worker = thread::Builder::new()
            .name("limacina-skin-shim".to_string())
            .spawn(move || run_server(listener, state, worker_shutdown))
            .map_err(|e| anyhow!("Не удалось запустить поток Yggdrasil-шима: {e}"))?;
        Ok(Self {
            url,
            shutdown,
            worker: Some(worker),
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn stop(self) {}
}

impl Drop for SkinServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_server(listener: TcpListener, state: Arc<SkinState>, shutdown: Arc<AtomicBool>) {
    let live = Arc::new(AtomicUsize::new(0));
    loop {
        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if live.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                    live.fetch_sub(1, Ordering::SeqCst);
                    drop(stream);
                    continue;
                }
                let state = Arc::clone(&state);
                let thread_live = Arc::clone(&live);
                let spawn_result = thread::Builder::new()
                    .name("limacina-skin-shim-conn".to_string())
                    .spawn(move || {
                        let result = handle_connection(stream, &state);
                        thread_live.fetch_sub(1, Ordering::SeqCst);
                        if let Err(e) = result {
                            log_err!("Офлайн-шим: ошибка обработки запроса: {}", e);
                        }
                    });
                if let Err(e) = spawn_result {
                    live.fetch_sub(1, Ordering::SeqCst);
                    log_err!("Офлайн-шим: не удалось запустить поток соединения: {}", e);
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                log_err!("Офлайн-шим: ошибка accept: {}", e);
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

fn handle_connection(mut stream: TcpStream, state: &SkinState) -> std::io::Result<()> {
    let deadline = Instant::now() + REQUEST_DEADLINE;
    let Some(path) = read_request_path(&mut stream, deadline) else {
        return Ok(());
    };
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let path = path.split('?').next().unwrap_or_default();

    if path == "/" {
        return respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            &metadata_body(),
        );
    }
    if path == PRIVILEGES_PATH {
        return respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            &privileges_body(),
        );
    }
    if path == BLOCKLIST_PATH {
        return respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            br#"{"blocked":[]}"#,
        );
    }
    if path == TEXTURE_PATH {
        return match state.skin.as_ref().map(|(bytes, _)| bytes.as_slice()) {
            Some(bytes) => respond(&mut stream, "200 OK", "image/png", bytes),
            None => respond_not_found(&mut stream),
        };
    }
    if profile_uuid(path).as_deref() == Some(state.uuid.as_str()) {
        return respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            &profile_body(state),
        );
    }
    respond_not_found(&mut stream)
}

fn respond_not_found(stream: &mut TcpStream) -> std::io::Result<()> {
    respond(
        stream,
        "404 Not Found",
        "application/json; charset=utf-8",
        NOT_FOUND_BODY,
    )
}

fn read_request_path(stream: &mut TcpStream, deadline: Instant) -> Option<String> {
    let mut buffer = [0u8; 2048];
    let mut request = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        stream.set_read_timeout(Some(remaining)).ok()?;
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                request.extend_from_slice(&buffer[..n]);
                if request.windows(4).any(|w| w == b"\r\n\r\n") || request.len() > 8192 {
                    break;
                }
            }
            Err(_) => return None,
        }
    }
    let head = String::from_utf8_lossy(&request);
    let request_line = head.lines().next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?;
    if method != "GET" {
        return None;
    }
    parts.next().map(|path| path.to_string())
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    stream.shutdown(Shutdown::Both)
}

fn metadata_body() -> Vec<u8> {
    serde_json::json!({
        "skinDomains": ["127.0.0.1", "localhost"],
        "meta": { "serverName": "Limacina" }
    })
    .to_string()
    .into_bytes()
}

fn privileges_body() -> Vec<u8> {
    serde_json::json!({
        "privileges": {
            "onlineChat": { "enabled": true },
            "multiplayerServer": { "enabled": true },
            "multiplayerRealms": { "enabled": true }
        }
    })
    .to_string()
    .into_bytes()
}

fn profile_body(state: &SkinState) -> Vec<u8> {
    let model = state.skin.as_ref().and_then(|(_, model)| model.clone());
    if state.skin.is_none() {
        return serde_json::json!({
            "id": state.uuid,
            "name": state.username,
            "properties": []
        })
        .to_string()
        .into_bytes();
    }

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0);

    let mut skin = serde_json::json!({
        "url": format!("{}/textures/skin.png", state.base_url),
    });
    if model.as_deref() == Some("slim") {
        skin["metadata"] = serde_json::json!({ "model": "slim" });
    }

    let texture_payload = serde_json::json!({
        "timestamp": timestamp,
        "profileId": state.uuid,
        "profileName": state.username,
        "isPublic": true,
        "textures": { "SKIN": skin },
    });

    serde_json::json!({
        "id": state.uuid,
        "name": state.username,
        "properties": [
            { "name": "textures", "value": base64_encode(texture_payload.to_string().as_bytes()) }
        ]
    })
    .to_string()
    .into_bytes()
}

fn profile_uuid(path: &str) -> Option<String> {
    let uuid = path.strip_prefix(PROFILE_PREFIX)?;
    if uuid.is_empty() {
        return None;
    }
    Some(normalize_uuid(uuid))
}

fn normalize_uuid(uuid: &str) -> String {
    uuid.trim()
        .trim_end_matches('/')
        .replace('-', "")
        .to_ascii_lowercase()
}

fn base64_encode(data: &[u8]) -> String {
    let mut result = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let packed = (b0 << 16) | (b1 << 8) | b2;
        result.push(BASE64_ALPHABET[(packed >> 18) as usize & 63] as char);
        result.push(BASE64_ALPHABET[(packed >> 12) as usize & 63] as char);
        result.push(if chunk.len() > 1 {
            BASE64_ALPHABET[(packed >> 6) as usize & 63] as char
        } else {
            '='
        });
        result.push(if chunk.len() > 2 {
            BASE64_ALPHABET[packed as usize & 63] as char
        } else {
            '='
        });
    }
    result
}

#[cfg(test)]
mod tests;
