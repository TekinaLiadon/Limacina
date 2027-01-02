use anyhow::{anyhow, Context, Result};

use crate::utils::errors::LauncherError;

pub fn header_raw<'a>(headers: &'a tauri::http::HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

pub fn decode_percent_header(raw: &str, header: &str) -> Result<String> {
    let bytes = raw.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            decoded.push(bytes[index]);
            index += 1;
            continue;
        }
        let hex = bytes
            .get(index + 1..index + 3)
            .ok_or_else(|| anyhow!("Некорректное значение заголовка {header}"))?;
        let hex = std::str::from_utf8(hex)
            .map_err(|_| anyhow!("Некорректное значение заголовка {header}"))?;
        if !hex.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return Err(anyhow!("Некорректное значение заголовка {header}"));
        }
        let byte = u8::from_str_radix(hex, 16)
            .map_err(|_| anyhow!("Некорректное значение заголовка {header}"))?;
        decoded.push(byte);
        index += 3;
    }
    String::from_utf8(decoded).with_context(|| format!("Некорректное значение заголовка {header}"))
}

pub fn required_text_header(headers: &tauri::http::HeaderMap, name: &str) -> Result<String> {
    let raw = header_raw(headers, name).ok_or_else(|| {
        anyhow!(LauncherError::InvalidInput(format!(
            "Не указан заголовок {name}"
        )))
    })?;
    decode_percent_header(raw, name)
}

pub fn optional_text_header(
    headers: &tauri::http::HeaderMap,
    name: &str,
) -> Result<Option<String>> {
    match header_raw(headers, name) {
        Some(raw) => Ok(Some(decode_percent_header(raw, name)?)),
        None => Ok(None),
    }
}

pub fn raw_body(body: &tauri::ipc::InvokeBody, what: &str) -> Result<Vec<u8>> {
    match body {
        tauri::ipc::InvokeBody::Raw(bytes) => Ok(bytes.clone()),
        tauri::ipc::InvokeBody::Json(_) => {
            Err(anyhow!(LauncherError::InvalidInput(what.to_string())))
        }
    }
}

pub fn optional_header<T>(
    headers: &tauri::http::HeaderMap,
    name: &str,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<Option<T>> {
    let Some(raw) = header_raw(headers, name) else {
        return Ok(None);
    };
    let parsed = parse(raw).ok_or_else(|| {
        anyhow!(LauncherError::InvalidInput(format!(
            "Некорректное значение заголовка {name}"
        )))
    })?;
    Ok(Some(parsed))
}

#[cfg(test)]
mod tests;
