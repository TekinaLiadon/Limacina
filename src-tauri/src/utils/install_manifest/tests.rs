use super::*;
use crate::test_support::LauncherDirGuard;

#[test]
fn manifest_round_trip_preserves_files() {
    let mut manifest = InstallManifest::default();
    merge_installed(&mut manifest, "fabric-loader-0.16.9.jar", "abc123");
    merge_installed(
        &mut manifest,
        "libraries/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar",
        "def456",
    );

    let json = serde_json::to_string(&manifest).expect("сериализация манифеста");
    let parsed: InstallManifest = serde_json::from_str(&json).expect("разбор манифеста");

    assert_eq!(
        parsed
            .files
            .get("fabric-loader-0.16.9.jar")
            .map(String::as_str),
        Some("abc123")
    );
    assert_eq!(parsed.files.len(), 2);
}

#[test]
fn merge_overwrites_existing_hash() {
    let mut manifest = InstallManifest::default();
    merge_installed(&mut manifest, "loader.jar", "old");
    merge_installed(&mut manifest, "loader.jar", "new");
    assert_eq!(
        manifest.files.get("loader.jar").map(String::as_str),
        Some("new")
    );
}

#[tokio::test]
async fn broken_manifest_loads_empty_and_is_repaired_on_save() {
    let dir = LauncherDirGuard::acquire("install_manifest_broken").await;
    dir.write_broken_install_manifest("Cordelia");

    let manifest = load_install_manifest("Cordelia")
        .await
        .expect("битый манифест должен читаться как пустой");
    assert!(
        manifest.files.is_empty(),
        "битый манифест должен быть пустым"
    );

    let mut repaired = InstallManifest::default();
    merge_installed(&mut repaired, "fabric-loader.jar", "abc123");
    save_install_manifest("Cordelia", &repaired)
        .await
        .expect("сохранение восстановленного манифеста");

    let manifest_path = dir.root().join("manifest").join("installed_Cordelia.json");
    let raw = std::fs::read_to_string(&manifest_path).expect("чтение манифеста");
    let parsed: InstallManifest = serde_json::from_str(&raw).expect("валидный json");
    assert_eq!(
        parsed.files.get("fabric-loader.jar").map(String::as_str),
        Some("abc123")
    );

    let again = load_install_manifest("Cordelia")
        .await
        .expect("чтение восстановленного манифеста");
    assert_eq!(
        again.files.get("fabric-loader.jar").map(String::as_str),
        Some("abc123")
    );
}
