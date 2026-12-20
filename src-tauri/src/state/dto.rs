use crate::state::launcher_config::LauncherConfig;
use crate::utils::env_info::{default_server_url, is_safe_relative_path, normalize_server_url};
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
    let mut normalized: Vec<String> = Vec::new();
    for raw in folders {
        let Some(folder) = normalize_folder(raw) else {
            continue;
        };
        if !normalized.iter().any(|existing| existing == &folder) {
            normalized.push(folder);
        }
    }
    normalized
}

pub fn normalize_additive_folders(folders: &[String], sync_folders: &[String]) -> Vec<String> {
    let strict = normalize_sync_folders(sync_folders);
    let mut normalized: Vec<String> = Vec::new();
    for raw in folders {
        let Some(folder) = normalize_folder(raw) else {
            continue;
        };
        if strict
            .iter()
            .any(|sync_folder| folders_overlap(&folder, sync_folder))
        {
            continue;
        }
        if !normalized.iter().any(|existing| existing == &folder) {
            normalized.push(folder);
        }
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

#[cfg(test)]
pub(crate) fn online_global_state(
    project: &str,
    username: &str,
    server_url: &str,
    with_session: bool,
) -> tokio::sync::Mutex<GlobalState> {
    tokio::sync::Mutex::new(GlobalState {
        project_config: ProjectConfig {
            project_name: project.to_string(),
            online: true,
            server_url: Some(server_url.to_string()),
            ..ProjectConfig::default()
        },
        session: with_session.then(|| SessionTokens {
            access_token: "token-1".to_string(),
            uuid: "uuid-1".to_string(),
            username: username.to_string(),
            project_name: project.to_string(),
        }),
        ..GlobalState::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_tokens_debug_masks_access_token() {
        let session = SessionTokens {
            access_token: "access-secret-value".to_string(),
            uuid: "uuid-1".to_string(),
            username: "Steve".to_string(),
            project_name: "Cordelia".to_string(),
        };

        let rendered = format!("{session:?}");

        assert!(
            !rendered.contains("access-secret-value"),
            "access_token не должен попадать в Debug: {rendered}"
        );
        assert!(rendered.contains("[redacted]"));
        assert!(
            rendered.contains("Steve"),
            "ник не секретен и остаётся в Debug: {rendered}"
        );
    }

    #[test]
    fn project_config_toml_round_trip_with_server_url() {
        let config = ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: "1.21.1".to_string(),
            mod_loader: ModLoader::NeoForge,
            loader_version: Some("21.1.234".to_string()),
            java_version: Some(21),
            jvm_args: vec!["-XX:+UseG1GC".to_string()],
            server_url: Some("http://mc.example.com:3000".to_string()),
            ..ProjectConfig::default()
        };

        let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
        let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");

        assert_eq!(parsed.project_name, "Cordelia");
        assert_eq!(parsed.mod_loader, ModLoader::NeoForge);
        assert_eq!(parsed.java_version, Some(21));
        assert_eq!(parsed.jvm_args, vec!["-XX:+UseG1GC".to_string()]);
        assert_eq!(
            parsed.server_url.as_deref(),
            Some("http://mc.example.com:3000")
        );
        assert!(parsed.online);
    }

    #[test]
    fn offline_project_config_toml_round_trip() {
        let config = ProjectConfig {
            project_name: "Sandbox".to_string(),
            mc_version: "1.20.4".to_string(),
            mod_loader: ModLoader::Fabric,
            loader_version: Some("0.16.9".to_string()),
            online: false,
            ..ProjectConfig::default()
        };

        let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
        let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");

        assert!(!parsed.online);
        assert_eq!(parsed.server_url, None);
        assert_eq!(parsed.mod_loader, ModLoader::Fabric);
    }

    #[test]
    fn project_config_toml_round_trip_with_auto_join_server() {
        let config = ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: "1.21.1".to_string(),
            auto_join_server: true,
            ..ProjectConfig::default()
        };

        let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
        assert!(toml_string.contains("autoJoinServer = true"));
        let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");
        assert!(parsed.auto_join_server);
    }

    #[test]
    fn old_config_without_new_fields_stays_online() {
        let toml_string = r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "neoforge"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
"#;

        let parsed: ProjectConfig = toml::from_str(toml_string).expect("разбор старого TOML");
        assert!(parsed.online);
        assert!(!parsed.initialized);
        assert_eq!(parsed.java_version, None);
        assert_eq!(parsed.server_url, None);
        assert_eq!(
            parsed.cpu_cores, None,
            "старый конфиг без cpuCores читается как «Авто»"
        );
    }

    #[test]
    fn project_config_toml_round_trip_with_cpu_cores() {
        let config = ProjectConfig {
            project_name: "Cordelia".to_string(),
            mc_version: "1.21.1".to_string(),
            cpu_cores: Some(4),
            ..ProjectConfig::default()
        };

        let toml_string = toml::to_string_pretty(&config).expect("сериализация в TOML");
        assert!(toml_string.contains("cpuCores = 4"));
        let parsed: ProjectConfig = toml::from_str(&toml_string).expect("разбор TOML");

        assert_eq!(parsed.cpu_cores, Some(4));
    }

    #[test]
    fn sync_folders_default_to_mods_and_keep_explicit_empty_list() {
        let old = r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "fabric"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
"#;
        let parsed: ProjectConfig = toml::from_str(old).expect("старый TOML без syncFolders");
        assert_eq!(parsed.sync_folders, vec!["mods".to_string()]);
        assert!(
            parsed.additive_folders.is_empty(),
            "без additiveFolders список добавочных папок пуст"
        );

        let empty = format!("{old}\nsyncFolders = []\n");
        let parsed_empty: ProjectConfig =
            toml::from_str(&empty).expect("TOML с пустым syncFolders");
        assert!(parsed_empty.sync_folders.is_empty());
    }

    #[test]
    fn additive_folders_load_from_toml_and_default_to_empty() {
        let missing: ProjectConfig = toml::from_str(
            r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "fabric"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
"#,
        )
        .expect("TOML без additiveFolders");
        assert!(missing.additive_folders.is_empty());

        let explicit: ProjectConfig = toml::from_str(
            r#"
projectName = "Cordelia"
mcVersion = "1.21.1"
modLoader = "fabric"
jvmArgs = []
minMemory = "-Xms512M"
maxMemory = "-Xmx4G"
syncFolders = ["mods"]
additiveFolders = ["configs", "resourcepacks"]
"#,
        )
        .expect("TOML с additiveFolders");
        assert_eq!(
            explicit.additive_folders,
            vec!["configs".to_string(), "resourcepacks".to_string()]
        );
    }

    #[test]
    fn normalize_additive_folders_cleans_paths_and_excludes_sync_overlap() {
        let sync = vec!["mods".to_string(), "strict/sub".to_string()];
        let additive = vec![
            " configs/ ".to_string(),
            "configs\\nested".to_string(),
            "resourcepacks".to_string(),
            "configs".to_string(),
            "mods".to_string(),
            "mods/extra".to_string(),
            "strict".to_string(),
            "strict/sub".to_string(),
            "strict/sub/nested".to_string(),
            "../escape".to_string(),
            "optional-mods".to_string(),
            "optional-mods/extra".to_string(),
            ".".to_string(),
        ];

        assert_eq!(
            normalize_additive_folders(&additive, &sync),
            vec![
                "configs".to_string(),
                "configs/nested".to_string(),
                "resourcepacks".to_string()
            ]
        );
        let config = ProjectConfig {
            sync_folders: sync,
            additive_folders: additive,
            ..ProjectConfig::default()
        };
        assert_eq!(
            config.normalized_additive_folders(),
            vec![
                "configs".to_string(),
                "configs/nested".to_string(),
                "resourcepacks".to_string()
            ]
        );
    }

    #[test]
    fn normalize_sync_folders_cleans_paths_and_skips_optional_mods() {
        let folders = vec![
            " mods/ ".to_string(),
            "/config".to_string(),
            "config\\sub".to_string(),
            "mods".to_string(),
            "../escape".to_string(),
            "optional-mods".to_string(),
            "optional-mods/extra".to_string(),
            ".".to_string(),
            "a/../b".to_string(),
        ];

        assert_eq!(
            normalize_sync_folders(&folders),
            vec![
                "mods".to_string(),
                "config".to_string(),
                "config/sub".to_string()
            ]
        );
    }

    #[test]
    fn resolved_server_url_prefers_project_value() {
        let config = ProjectConfig {
            server_url: Some("mc.example.com:3000/".to_string()),
            ..ProjectConfig::default()
        };
        assert_eq!(
            config.resolved_server_url().as_deref(),
            Some("https://mc.example.com:3000")
        );

        let empty = ProjectConfig {
            server_url: Some("   ".to_string()),
            ..ProjectConfig::default()
        };
        assert_eq!(empty.resolved_server_url(), default_server_url());
        assert_eq!(
            ProjectConfig::default().resolved_server_url(),
            default_server_url()
        );
    }

    #[test]
    fn resolved_server_url_registers_project_url_for_redaction() {
        let config = ProjectConfig {
            server_url: Some("http://10.7.7.7:9000/".to_string()),
            ..ProjectConfig::default()
        };
        assert_eq!(
            config.resolved_server_url().as_deref(),
            Some("http://10.7.7.7:9000")
        );

        let redacted = crate::utils::tauri_err::redact_known_server_urls(
            "Сервер http://10.7.7.7:9000 вернул 500".to_string(),
        );
        assert!(
            !redacted.contains("10.7.7.7"),
            "адрес проекта должен маскироваться после resolved_server_url: {redacted}"
        );
        assert_eq!(
            redacted, "Сервер <адрес сервера> вернул 500",
            "адрес заменяется той же заглушкой, что и адрес сборки"
        );
    }
}
