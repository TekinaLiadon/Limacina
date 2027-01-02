use crate::state::launcher_config::LauncherConfig;
use crate::utils::env_info::{default_server_url, is_safe_relative_path, normalize_server_url};
use crate::utils::errors::LauncherError;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ModLoader {
    #[default]
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    pub project_name: String,
    pub mc_version: String,
    pub mod_loader: ModLoader,
    pub loader_version: Option<String>,
    pub java_path: Option<String>,
    #[serde(default)]
    pub java_version: Option<u32>,
    pub jvm_args: Vec<String>,
    #[serde(default)]
    pub cpu_cores: Option<u16>,
    pub min_memory: String,
    pub max_memory: String,
    #[serde(default = "default_true")]
    pub online: bool,
    #[serde(default)]
    pub initialized: bool,

    #[serde(default)]
    pub server_url: Option<String>,

    #[serde(default)]
    pub auto_join_server: bool,

    #[serde(default)]
    pub optional_mods: Vec<String>,

    #[serde(default = "default_sync_folders")]
    pub sync_folders: Vec<String>,

    #[serde(default)]
    pub additive_folders: Vec<String>,
}

pub(crate) fn default_true() -> bool {
    true
}

pub(crate) fn default_sync_folders() -> Vec<String> {
    vec!["mods".to_string()]
}

fn normalize_folder(raw: &str) -> Option<String> {
    let cleaned = raw.trim().replace('\\', "/");
    let folder = cleaned.trim_matches('/');
    if folder.is_empty() || !is_safe_relative_path(folder) {
        return None;
    }
    if folder
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    if folder == "optional-mods" || folder.starts_with("optional-mods/") {
        return None;
    }
    Some(folder.to_string())
}

fn folders_overlap(left: &str, right: &str) -> bool {
    left == right
        || left.starts_with(&format!("{right}/"))
        || right.starts_with(&format!("{left}/"))
}

pub fn normalize_sync_folders(folders: &[String]) -> Vec<String> {
    normalize_unique_folders(folders, |_| true)
}

pub fn normalize_additive_folders(folders: &[String], sync_folders: &[String]) -> Vec<String> {
    let strict = normalize_sync_folders(sync_folders);
    normalize_unique_folders(folders, |folder| {
        !strict
            .iter()
            .any(|sync_folder| folders_overlap(folder, sync_folder))
    })
}

fn normalize_unique_folders(folders: &[String], keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut normalized: Vec<String> = Vec::new();
    for raw in folders {
        let Some(folder) = normalize_folder(raw) else {
            continue;
        };
        if !keep(&folder) {
            continue;
        }
        if normalized.iter().any(|existing| existing == &folder) {
            continue;
        }
        normalized.push(folder);
    }
    normalized
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            project_name: String::new(),
            mc_version: String::new(),
            mod_loader: ModLoader::Vanilla,
            loader_version: None,
            java_path: None,
            java_version: None,
            jvm_args: Vec::new(),
            cpu_cores: None,
            min_memory: "-Xms512M".to_string(),
            max_memory: "-Xmx4G".to_string(),
            online: true,
            initialized: false,
            server_url: None,
            auto_join_server: false,
            optional_mods: Vec::new(),
            sync_folders: default_sync_folders(),
            additive_folders: Vec::new(),
        }
    }
}

impl ProjectConfig {
    pub fn normalized_sync_folders(&self) -> Vec<String> {
        normalize_sync_folders(&self.sync_folders)
    }

    pub fn normalized_additive_folders(&self) -> Vec<String> {
        normalize_additive_folders(&self.additive_folders, &self.sync_folders)
    }

    pub fn resolved_server_url(&self) -> Option<String> {
        match self.server_url.as_deref() {
            Some(url) if !url.trim().is_empty() => {
                let resolved = normalize_server_url(url);
                crate::utils::tauri_err::remember_server_url(&resolved);
                Some(resolved)
            }
            _ => default_server_url(),
        }
    }
}

#[derive(Clone)]
pub struct SessionTokens {
    pub access_token: String,
    pub uuid: String,
    pub username: String,
    pub project_name: String,
}

impl std::fmt::Debug for SessionTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTokens")
            .field("access_token", &"[redacted]")
            .field("uuid", &self.uuid)
            .field("username", &self.username)
            .field("project_name", &self.project_name)
            .finish()
    }
}

#[derive(Default)]
pub struct GlobalState {
    pub project_config: ProjectConfig,
    pub session: Option<SessionTokens>,
    pub launcher_config: Option<LauncherConfig>,
    pub app_version: String,
}

impl GlobalState {
    pub fn session(&self) -> Result<&SessionTokens> {
        self.session
            .as_ref()
            .ok_or_else(|| anyhow!(LauncherError::NoSession))
    }

    pub fn session_uuid(&self) -> Result<String> {
        Ok(self.session()?.uuid.clone())
    }

    pub fn session_username(&self) -> Result<String> {
        Ok(self.session()?.username.clone())
    }

    pub fn session_for_project(&self, project: &str) -> Result<&SessionTokens> {
        let session = self.session()?;
        if session.project_name != project {
            bail!(LauncherError::SessionMismatch(
                session.project_name.clone(),
                project.to_string()
            ));
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests;
