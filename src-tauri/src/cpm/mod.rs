use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

pub const MODEL_HEADER: u8 = 0x53;
pub const SKIN_TYPE_SLIM: u8 = 0;
pub const SKIN_TYPE_DEFAULT: u8 = 1;

const PART_END: u8 = 0;
const PART_SKIN_TYPE: u8 = 11;
const PART_DEFINITION_LINK: u8 = 4;
const LINK_MAX_LEN: usize = 255;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ModelFormat {
    #[default]
    Cpm,
    Bbmodel,
}

impl<'de> Deserialize<'de> for ModelFormat {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = serde_json::Value::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            Some("bbmodel") => Self::Bbmodel,
            _ => Self::Cpm,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CpmModelEntry {
    pub id: Option<i64>,
    pub file: String,
    pub name: String,
    pub url: Option<String>,
    pub skin_type: Option<u8>,
    pub offline: bool,
    #[serde(default)]
    pub format: Option<ModelFormat>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct CpmModelManifest {
    #[serde(default)]
    pub models: Vec<CpmModelEntry>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RebindDecision {
    Keep,
    Select(String),
    Clear,
}

fn write_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push(((value & 0x7F) as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn write_utf(out: &mut Vec<u8>, s: &str) {
    write_varint(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn with_checksum(body: &[u8]) -> Vec<u8> {
    let mut sum: u32 = 0;
    for &b in body {
        sum = (sum + b as u32) & 0xFFFF;
    }
    let mut out = Vec::with_capacity(body.len() + 3);
    out.push(MODEL_HEADER);
    out.extend_from_slice(body);
    out.push((sum >> 8) as u8);
    out.push((sum & 0xFF) as u8);
    out
}

pub fn build_link_definition(url: &str, skin_type: u8) -> Result<Vec<u8>> {
    let link = format!("raw:{url}");
    let link_bytes = link.as_bytes();
    if link_bytes.len() > LINK_MAX_LEN {
        bail!(
            "Слишком длинная ссылка на модель: {} байт, максимум {}",
            link_bytes.len(),
            LINK_MAX_LEN
        );
    }

    let mut body = Vec::new();
    body.push(PART_SKIN_TYPE);
    write_varint(&mut body, 1);
    body.push(skin_type);
    body.push(PART_DEFINITION_LINK);
    write_varint(&mut body, link_bytes.len() as u32 + 1);
    body.push(link_bytes.len() as u8);
    body.extend_from_slice(link_bytes);
    body.push(PART_END);
    write_varint(&mut body, 0);
    Ok(with_checksum(&body))
}

pub fn build_player_model_file(name: &str, data_block: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    write_utf(&mut body, name);
    write_utf(&mut body, "");
    write_varint(&mut body, data_block.len() as u32);
    body.extend_from_slice(data_block);
    write_varint(&mut body, 0);
    write_varint(&mut body, 0);
    with_checksum(&body)
}

pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed: String = cleaned.trim().chars().take(48).collect();
    let trimmed = trimmed.trim_end().to_string();
    if trimmed.is_empty() {
        "model".to_string()
    } else {
        trimmed
    }
}

pub fn model_file_name(id: i64, name: &str) -> String {
    format!("limacina_{}_{}.cpmmodel", id, sanitize_file_name(name))
}

pub fn local_model_file_name(name: &str) -> String {
    format!("limacina_local_{}.cpmmodel", sanitize_file_name(name))
}

pub fn parse_cpm_config(content: Option<&str>) -> serde_json::Map<String, serde_json::Value> {
    match content {
        Some(content) => serde_json::from_str(content).unwrap_or_default(),
        None => Default::default(),
    }
}

fn update_cpm_config(
    content: Option<&str>,
    mutate: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>) -> bool,
) -> Result<Option<String>> {
    let mut root = parse_cpm_config(content);
    if !mutate(&mut root) {
        return Ok(None);
    }
    Ok(Some(serde_json::to_string_pretty(&root)?))
}

pub fn merge_selected_model(content: Option<&str>, file_name: &str) -> Result<Option<String>> {
    update_cpm_config(content, |root| {
        if root.get("selectedModel").and_then(|v| v.as_str()) == Some(file_name) {
            return false;
        }
        root.insert(
            "selectedModel".to_string(),
            serde_json::Value::String(file_name.to_string()),
        );
        true
    })
}

pub fn remove_selected_model(content: Option<&str>) -> Result<Option<String>> {
    update_cpm_config(content, |root| root.remove("selectedModel").is_some())
}

pub fn rebind_selection(
    manifest: &CpmModelManifest,
    selected: Option<&str>,
    selected_exists: bool,
    added_new: bool,
) -> RebindDecision {
    let stale = selected.is_some() && !selected_exists;
    let needs_rebind = stale || (selected.is_none() && added_new);
    if !needs_rebind {
        return RebindDecision::Keep;
    }
    match manifest.models.iter().rfind(|model| !model.offline) {
        Some(entry) => RebindDecision::Select(entry.file.clone()),
        None if stale => RebindDecision::Clear,
        None => RebindDecision::Keep,
    }
}

#[cfg(test)]
mod tests;
