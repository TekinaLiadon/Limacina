use super::*;

fn sources(hardware: &str) -> (Option<&str>, Option<&str>, Option<&str>, &str) {
    (
        Some("gaming-pc"),
        Some(hardware),
        Some("machine-guid-1111"),
        "/home/player/.config/Limacina|linux",
    )
}

#[test]
fn same_sources_give_same_id() {
    let (host, hw, os_id, fallback) = sources("W1KS427111E");

    let first = install_id_from_sources(host, hw, os_id, fallback);
    let second = install_id_from_sources(host, hw, os_id, fallback);

    assert_eq!(first, second);
}

#[test]
fn different_hardware_changes_id() {
    let (host, _, os_id, fallback) = sources("W1KS427111E");

    let first = install_id_from_sources(host, Some("W1KS427111E"), os_id, fallback);
    let second = install_id_from_sources(host, Some("W9YY22900KF"), os_id, fallback);

    assert_ne!(first, second);
}

#[test]
fn different_hostname_changes_id() {
    let (_, hw, os_id, fallback) = sources("W1KS427111E");

    let first = install_id_from_sources(Some("gaming-pc"), hw, os_id, fallback);
    let second = install_id_from_sources(Some("laptop"), hw, os_id, fallback);

    assert_ne!(first, second);
}

#[test]
fn different_machine_id_changes_id_when_hardware_missing() {
    let fallback = "/home/player/.config/Limacina|linux";

    let first = install_id_from_sources(Some("pc"), None, Some("machine-1"), fallback);
    let second = install_id_from_sources(Some("pc"), None, Some("machine-2"), fallback);

    assert_ne!(first, second);
}

#[test]
fn placeholder_hardware_falls_back_to_machine_id() {
    let fallback = "/home/player/.config/Limacina|linux";
    let placeholders = [
        "To be filled by O.E.M.",
        "Default string",
        "Not Set",
        "00000000-0000-0000-0000-000000000000",
        "0",
        "",
        "   ",
    ];

    for placeholder in placeholders {
        let with_placeholder =
            install_id_from_sources(Some("pc"), Some(placeholder), Some("machine-1"), fallback);
        let with_machine = install_id_from_sources(Some("pc"), None, Some("machine-1"), fallback);

        assert_eq!(
            with_placeholder, with_machine,
            "плейсхолдер {placeholder:?} должен отбрасываться"
        );
    }
}

#[test]
fn missing_sources_give_deterministic_fallback_id() {
    let fallback = "/home/player/.config/Limacina|linux";

    let first = install_id_from_sources(None, None, None, fallback);
    let second = install_id_from_sources(None, None, None, fallback);

    assert_eq!(first, second);
    assert!(!first.is_empty());
    assert!(first.starts_with("v1-"));
}

#[test]
fn id_has_version_prefix_and_hex_body() {
    let id = install_id_from_sources(Some("pc"), Some("W1KS427111E"), None, "fallback");

    assert!(id.starts_with("v1-"));
    let body = &id["v1-".len()..];
    assert_eq!(body.len(), ID_HEX_LEN);
    assert!(body.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn partition_suffix_detected_for_ata_and_nvme_names() {
    assert_eq!(partition_suffix("ata-SSD_123-part1"), Some("-part1"));
    assert_eq!(partition_suffix("nvme-eui.002538-part2"), Some("-part2"));
    assert_eq!(partition_suffix("wwn-0x5000-part12"), Some("-part12"));
    assert_eq!(partition_suffix("ata-SSD_123"), None);
}

#[test]
fn disk_name_strips_partition_suffix() {
    assert_eq!(disk_name_from_partition("ata-SSD_123-part1"), "ata-SSD_123");
    assert_eq!(
        disk_name_from_partition("nvme-eui.002538"),
        "nvme-eui.002538"
    );
}

#[test]
fn placeholder_detection_covers_known_garbage() {
    assert!(is_placeholder(""));
    assert!(is_placeholder("  "));
    assert!(is_placeholder("0"));
    assert!(is_placeholder("00000000-0000-0000-0000-000000000000"));
    assert!(is_placeholder("To Be Filled By O.E.M."));
    assert!(is_placeholder("Default string"));
    assert!(is_placeholder("Not Set"));
}

#[test]
fn placeholder_detection_keeps_real_serials() {
    assert!(!is_placeholder("W1KS427111E"));
    assert!(!is_placeholder("ata-SSD_123"));
    assert!(!is_placeholder("machine-guid-abc"));
}

#[test]
fn machine_id_paths_cover_systemd_and_dbus() {
    assert!(MACHINE_ID_PATHS.contains(&"/etc/machine-id"));
    assert!(MACHINE_ID_PATHS.contains(&"/var/lib/dbus/machine-id"));
}

#[test]
#[cfg(not(target_os = "windows"))]
fn fallback_anchor_uses_config_dir_and_os() {
    let anchor = collect_fallback_anchor();

    assert!(!anchor.is_empty());
    assert!(anchor.contains(get_current_os()));
}
