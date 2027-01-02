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
