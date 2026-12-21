use anyhow::Result;
use std::path::Path;
use std::sync::OnceLock;

use crate::log_err;

static UNINSTALL_REGISTRY_KEY: OnceLock<String> = OnceLock::new();

const DATA_PATH_VALUE: &str = "DataPath";
const CONFIG_DIR_VALUE: &str = "ConfigDir";
const LAUNCHER_NAME_VALUE: &str = "LauncherName";
const CREDENTIALS_VALUE: &str = "Credentials";
const CREDENTIAL_LIST_SEPARATOR: char = '|';

pub(crate) fn init_uninstall_registry_key(config: &tauri::Config) {
    if let Some(key) = uninstall_registry_key(config) {
        let _ = UNINSTALL_REGISTRY_KEY.set(key);
    }
}

fn uninstall_registry_key(config: &tauri::Config) -> Option<String> {
    let publisher = config
        .bundle
        .publisher
        .as_deref()
        .or_else(|| config.identifier.split('.').nth(1));
    let product_name = config.product_name.as_deref()?;
    Some(match publisher {
        Some(publisher) => format!("Software\\{}\\{}", publisher, product_name),
        None => format!("Software\\{}", product_name),
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UninstallState {
    pub data_path: std::path::PathBuf,
    pub config_dir: std::path::PathBuf,
    pub launcher_name: String,
}

impl UninstallState {
    pub(crate) fn registry_values(&self) -> [(&'static str, String); 3] {
        [
            (
                DATA_PATH_VALUE,
                self.data_path.to_string_lossy().to_string(),
            ),
            (
                CONFIG_DIR_VALUE,
                self.config_dir.to_string_lossy().to_string(),
            ),
            (LAUNCHER_NAME_VALUE, self.launcher_name.clone()),
        ]
    }
}

pub(crate) fn remember_data_path(path: &Path) {
    let state = UninstallState {
        data_path: path.to_path_buf(),
        config_dir: crate::state::launcher_config::LauncherConfig::config_dir()
            .unwrap_or_else(|e| {
                log_err!("Не удалось определить папку настроек для деинсталлера: {e:#}");
                std::path::PathBuf::new()
            }),
        launcher_name: crate::utils::env_info::get_launcher_name(),
    };
    if let Err(e) = write_registry_values(state.registry_values()) {
        log_err!("Не удалось сохранить пути для деинсталлера: {e:#}");
    }
}

pub(crate) fn remember_credentials() {
    let launcher_name = crate::utils::env_info::get_launcher_name();
    let targets = match enumerate_credential_targets() {
        Ok(targets) => targets,
        Err(e) => {
            log_err!("Не удалось перечислить сохранённые аккаунты для деинсталлера: {e:#}");
            return;
        }
    };
    let credentials = join_credential_names(&select_launcher_credentials(
        &targets,
        &launcher_name,
    ));
    if let Err(e) = write_registry_values([(CREDENTIALS_VALUE, credentials)]) {
        log_err!("Не удалось сохранить список аккаунтов для деинсталлера: {e:#}");
    }
}

pub(crate) fn select_launcher_credentials(
    targets: &[String],
    launcher_name: &str,
) -> Vec<String> {
    let suffix = format!(".{}", launcher_name.to_lowercase());
    targets
        .iter()
        .filter(|target| target.to_lowercase().ends_with(&suffix))
        .cloned()
        .collect()
}

pub(crate) fn join_credential_names(targets: &[String]) -> String {
    targets
        .iter()
        .filter(|target| !target.contains(CREDENTIAL_LIST_SEPARATOR))
        .cloned()
        .collect::<Vec<String>>()
        .join(&CREDENTIAL_LIST_SEPARATOR.to_string())
}

#[cfg(target_os = "windows")]
fn write_registry_values<const N: usize>(values: [(&str, String); N]) -> Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    use crate::utils::errors::LauncherError;

    let Some(key) = UNINSTALL_REGISTRY_KEY.get() else {
        return Ok(());
    };

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (subkey, _) = hkcu.create_subkey(key).map_err(|e| {
        LauncherError::DiskIo(format!("Не удалось открыть ключ реестра {key}: {e:#}"))
    })?;
    for (name, value) in values {
        subkey.set_value(name, &value).map_err(|e| {
            LauncherError::DiskIo(format!("Не удалось записать {name} в реестр {key}: {e:#}"))
        })?;
    }

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn write_registry_values<const N: usize>(_values: [(&str, String); N]) -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
fn enumerate_credential_targets() -> Result<Vec<String>> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use windows::core::PWSTR;
    use windows::Win32::Foundation::FILETIME;

    #[repr(C)]
    struct CredentialW {
        flags: u32,
        kind: u32,
        target_name: PWSTR,
        comment: PWSTR,
        last_written: FILETIME,
        blob_size: u32,
        blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut c_void,
        target_alias: PWSTR,
        user_name: PWSTR,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn CredEnumerateW(
            filter: *const u16,
            flags: u32,
            count: *mut u32,
            credentials: *mut *mut *mut CredentialW,
        ) -> i32;
        fn CredFree(buffer: *const c_void);
    }

    let mut count: u32 = 0;
    let mut list: *mut *mut CredentialW = null_mut();
    let status = unsafe { CredEnumerateW(null(), 0, &mut count, &mut list) };
    if status == 0 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context("Не удалось перечислить сохранённые аккаунты Windows"));
    }

    let targets = (0..count as usize)
        .filter_map(|index| unsafe {
            (*(*list.add(index))).target_name.to_string().ok()
        })
        .collect();

    unsafe { CredFree(list.cast_const().cast()) };

    Ok(targets)
}

#[cfg(not(target_os = "windows"))]
fn enumerate_credential_targets() -> Result<Vec<String>> {
    Ok(Vec::new())
}

#[cfg(target_os = "windows")]
pub(crate) fn machine_guid() -> Option<String> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Cryptography")
        .ok()?;
    key.get_value("MachineGuid").ok()
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub(crate) fn machine_guid() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::utils::config::BundleConfig;
    use tauri::Config;

    fn config(identifier: &str, publisher: Option<&str>, product_name: Option<&str>) -> Config {
        Config {
            identifier: identifier.to_string(),
            product_name: product_name.map(str::to_string),
            bundle: BundleConfig {
                publisher: publisher.map(str::to_string),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn registry_key_uses_publisher_when_present() {
        let config = config("com.tekina.limacina", Some("Tekina"), Some("Limacina"));

        assert_eq!(
            uninstall_registry_key(&config).as_deref(),
            Some("Software\\Tekina\\Limacina")
        );
    }

    #[test]
    fn registry_key_falls_back_to_identifier_segment() {
        let config = config("com.tekina.limacina", None, Some("Limacina"));

        assert_eq!(
            uninstall_registry_key(&config).as_deref(),
            Some("Software\\tekina\\Limacina")
        );
    }

    #[test]
    fn registry_key_skips_product_without_product_name() {
        let config = config("com.tekina.limacina", Some("Tekina"), None);

        assert!(uninstall_registry_key(&config).is_none());
    }

    #[test]
    fn uninstall_values_expose_data_path_config_dir_and_launcher_name() {
        let state = UninstallState {
            data_path: std::path::PathBuf::from(r"E:\Limacina"),
            config_dir: std::path::PathBuf::from(r"C:\Users\u\AppData\Roaming\Cordelia"),
            launcher_name: "Cordelia".to_string(),
        };

        assert_eq!(
            state.registry_values(),
            [
                ("DataPath", r"E:\Limacina".to_string()),
                (
                    "ConfigDir",
                    r"C:\Users\u\AppData\Roaming\Cordelia".to_string()
                ),
                ("LauncherName", "Cordelia".to_string()),
            ]
        );
    }

    #[test]
    fn launcher_credentials_keep_only_targets_of_this_launcher() {
        let targets = vec![
            "Avelmor_arvey_refresh_token.Limacina".to_string(),
            "fallback_obfuscation_secret.limacina".to_string(),
            "Cordelia_Tereya.Cordelia".to_string(),
            "other.NotLimacina".to_string(),
            "Limacina".to_string(),
        ];

        assert_eq!(
            select_launcher_credentials(&targets, "Limacina"),
            vec![
                "Avelmor_arvey_refresh_token.Limacina".to_string(),
                "fallback_obfuscation_secret.limacina".to_string(),
            ]
        );
    }

    #[test]
    fn launcher_credentials_list_is_empty_without_matches() {
        let targets = vec!["Cordelia_Tereya.Cordelia".to_string()];

        assert!(select_launcher_credentials(&targets, "Limacina").is_empty());
    }

    #[test]
    fn credential_names_are_joined_with_separator_and_unsafe_names_are_dropped() {
        let targets = vec![
            "a.Limacina".to_string(),
            "with|pipe.Limacina".to_string(),
            "b.Limacina".to_string(),
        ];

        assert_eq!(join_credential_names(&targets), "a.Limacina|b.Limacina");
        assert_eq!(join_credential_names(&[]), "");
    }

    #[test]
    fn stored_credentials_are_enumerated_as_plain_names() {
        let targets = enumerate_credential_targets().expect("перечисление credentials");

        assert!(targets.iter().all(|target| !target.contains('\0')));
    }
}
