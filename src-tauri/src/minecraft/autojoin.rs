use anyhow::Result;
use std::cmp::Ordering;
use std::io::Read;
use std::path::Path;

use crate::utils::errors::LauncherError;
use crate::utils::{compare_versions, release_version};

fn split_server_address(address: &str) -> (&str, Option<&str>) {
    let trimmed = address.trim();

    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((host, tail)) = rest.split_once(']') {
            let port = tail
                .strip_prefix(':')
                .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
            return (host, port);
        }
        return (trimmed, None);
    }

    if trimmed.matches(':').count() > 1 {
        return (trimmed, None);
    }

    let trimmed = trimmed.trim_end_matches(':');
    match trimmed.rsplit_once(':') {
        Some((host, port))
            if !host.is_empty() && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) =>
        {
            (host, Some(port))
        }
        _ => (trimmed, None),
    }
}

const QUICK_PLAY_RELEASE: &str = "1.20.3";
const QUICK_PLAY_SNAPSHOT: (u32, u32) = (23, 41);

fn snapshot_year_week(base_version: &str) -> Option<(u32, u32)> {
    let year = base_version.get(0..2)?.parse::<u32>().ok()?;
    if base_version.get(2..3) != Some("w") {
        return None;
    }
    let week = base_version.get(3..5)?.parse::<u32>().ok()?;
    let revision = base_version.get(5..)?;
    if revision.is_empty() || !revision.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    Some((year, week))
}

fn supports_quick_play(base_version: &str) -> bool {
    let is_release = base_version.chars().all(|c| c.is_ascii_digit() || c == '.')
        && base_version.chars().any(|c| c.is_ascii_digit());
    if is_release {
        return compare_versions(base_version, QUICK_PLAY_RELEASE) != Ordering::Less;
    }
    match snapshot_year_week(base_version) {
        Some((year, week)) => (year, week) >= QUICK_PLAY_SNAPSHOT,
        None => false,
    }
}

pub fn auto_join_args(address: &str, mc_version: &str) -> Vec<String> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let (host, port) = split_server_address(trimmed);
    let base_version = release_version(mc_version);

    if supports_quick_play(base_version) {
        match port {
            Some(port) if host.contains(':') => vec![
                "--quickPlayMultiplayer".to_string(),
                format!("[{host}]:{port}"),
            ],
            Some(port) => vec![
                "--quickPlayMultiplayer".to_string(),
                format!("{host}:{port}"),
            ],
            None => vec!["--quickPlayMultiplayer".to_string(), host.to_string()],
        }
    } else {
        let mut args = vec!["--server".to_string(), host.to_string()];
        if let Some(port) = port {
            args.push("--port".to_string());
            args.push(port.to_string());
        }
        args
    }
}

#[derive(serde::Deserialize)]
struct ServersDatRoot {
    #[serde(default)]
    servers: Vec<ServerEntry>,
}

#[derive(serde::Deserialize)]
struct ServerEntry {
    #[serde(default)]
    ip: Option<String>,
}

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

fn is_zlib_header(raw: &[u8]) -> bool {
    if raw.len() < 2 {
        return false;
    }
    let cmf = raw[0] as u16;
    let flg = raw[1] as u16;
    cmf & 0x0f == 8 && (cmf << 8 | flg).is_multiple_of(31)
}

fn inflate(mut decoder: impl Read, path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    decoder.read_to_end(&mut data).map_err(|e| {
        LauncherError::ManifestParse(format!("Не удалось распаковать {path:?}: {e:#}"))
    })?;
    Ok(data)
}

fn decode_nbt_container(raw: Vec<u8>, path: &Path) -> Result<Vec<u8>> {
    if raw.starts_with(&GZIP_MAGIC) {
        inflate(flate2::read::GzDecoder::new(raw.as_slice()), path)
    } else if is_zlib_header(&raw) {
        inflate(flate2::read::ZlibDecoder::new(raw.as_slice()), path)
    } else if raw.first().is_some_and(|byte| *byte <= 12) {
        Ok(raw)
    } else {
        Err(LauncherError::ManifestParse(format!(
            "Неизвестный формат NBT файла {path:?} (первые байты: {:02x?})",
            &raw[..raw.len().min(4)]
        ))
        .into())
    }
}

pub fn first_server_address(game_dir: &Path) -> Result<Option<String>> {
    let path = game_dir.join("servers.dat");
    if !path.exists() {
        return Ok(None);
    }

    let raw = std::fs::read(&path)
        .map_err(|e| LauncherError::DiskIo(format!("Не удалось открыть {path:?}: {e:#}")))?;
    let data = decode_nbt_container(raw, &path)?;

    let root: ServersDatRoot = fastnbt::from_bytes(data.as_slice()).map_err(|e| {
        LauncherError::ManifestParse(format!("Не удалось разобрать {path:?}: {e:#}"))
    })?;

    Ok(root
        .servers
        .first()
        .and_then(|entry| entry.ip.clone())
        .map(|ip| ip.trim().to_string())
        .filter(|ip| !ip.is_empty()))
}

#[cfg(test)]
mod tests;
