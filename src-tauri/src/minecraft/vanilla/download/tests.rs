use super::{
    collect_asset_index_target, collect_asset_targets, collect_client_jar_target,
    collect_library_targets, collect_natives_to_extract, count_missing_asset_bytes,
    extract_natives, extract_natives_phase, library_artifact_target, natives_match_version,
    preflight_asset_disk_space, should_download_library_for, Artifact, AssetIndexContent,
    NATIVES_VERSION_MARKER, PHASE_NATIVES,
};
use crate::utils::env_info::{get_arch_label, get_current_os};
#[tokio::test]
async fn preflight_passes_when_assets_already_present() {
    let dir = LauncherDirGuard::acquire("preflight_present").await;
    let base = dir.project_dir("Cordelia");
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
        "objects": { "a.png": { "hash": "abcdef1234567890abcdef1234567890abcdef12", "size": 1024 } }
    }))
    .unwrap();
    std_fs::create_dir_all(base.join("assets/objects/ab")).unwrap();
    std_fs::write(
        base.join("assets/objects/ab/abcdef1234567890abcdef1234567890abcdef12"),
        b"x",
    )
    .unwrap();

    preflight_asset_disk_space(&base, &index)
        .await
        .expect("все ассеты на месте — проверка свободного места проходит");
}

#[tokio::test]
async fn preflight_errors_when_not_enough_space() {
    let dir = LauncherDirGuard::acquire("preflight_tight").await;
    let base = dir.project_dir("Cordelia");
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
            "objects": { "a.png": { "hash": "abcdef1234567890abcdef1234567890abcdef12", "size": u64::MAX } }
        }))
        .unwrap();

    let error = preflight_asset_disk_space(&base, &index)
        .await
        .expect_err("непомерный размер ассетов должен выявлять нехватку места");

    assert!(
        error.to_string().contains("Недостаточно свободного места"),
        "ошибка должна сообщать о нехватке места: {error}"
    );
}

#[test]
fn asset_targets_reject_short_hashes() {
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
        "objects": { "a.png": { "hash": "x", "size": 1 } }
    }))
    .unwrap();

    let result = collect_asset_targets(&index);

    assert!(
        result.is_err(),
        "хеш короче двух символов не должен паниковать, а давать ошибку"
    );
}

#[test]
fn asset_targets_reject_non_hex_hashes() {
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
        "objects": { "a.png": { "hash": "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", "size": 1 } }
    }))
    .unwrap();

    let result = collect_asset_targets(&index);

    assert!(
        result.is_err(),
        "не-hex хеш ассета должен давать русскую ошибку, а не путь с мусором"
    );
}

#[test]
fn asset_targets_map_hash_prefixes() {
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
        "objects": { "a.png": { "hash": "abcdef1234567890abcdef1234567890abcdef12", "size": 1 } }
    }))
    .unwrap();

    let targets = collect_asset_targets(&index).expect("валидные ассеты");

    assert_eq!(targets.len(), 1);
    assert_eq!(
        targets[0].rel_path,
        PathBuf::from("assets/objects/ab/abcdef1234567890abcdef1234567890abcdef12")
    );
}

#[test]
fn asset_targets_dedupe_duplicate_hashes() {
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
        "objects": {
            "a.png": { "hash": "abcdef1234567890abcdef1234567890abcdef12", "size": 10 },
            "b.png": { "hash": "abcdef1234567890abcdef1234567890abcdef12", "size": 10 },
            "c.png": { "hash": "1234567890abcdef1234567890abcdef12345678", "size": 20 }
        }
    }))
    .unwrap();

    let targets = collect_asset_targets(&index).expect("валидные ассеты");

    assert_eq!(
        targets.len(),
        2,
        "разные имена с одним хешем должны давать одну цель: {targets:?}"
    );
    let unique: HashSet<&PathBuf> = targets.iter().map(|target| &target.rel_path).collect();
    assert_eq!(
        unique.len(),
        targets.len(),
        "пути целей не должны повторяться"
    );
}

#[tokio::test]
async fn count_missing_asset_bytes_count_duplicate_hashes_once() {
    let dir = LauncherDirGuard::acquire("preflight_dedup").await;
    let base = dir.project_dir("Cordelia");
    let hash = "abcdef1234567890abcdef1234567890abcdef12";
    let index: AssetIndexContent = serde_json::from_value(serde_json::json!({
        "objects": {
            "a.png": { "hash": hash, "size": 1024 },
            "b.png": { "hash": hash, "size": 1024 }
        }
    }))
    .unwrap();

    assert_eq!(
        count_missing_asset_bytes(&base, &index).await,
        1024,
        "дубль хеша должен учитываться в прогнозе места один раз"
    );

    std_fs::create_dir_all(base.join("assets/objects/ab")).unwrap();
    std_fs::write(base.join(format!("assets/objects/ab/{hash}")), b"x").unwrap();

    assert_eq!(count_missing_asset_bytes(&base, &index).await, 0);
}

use crate::minecraft::vanilla::structs::VersionDetailsManifest;
use crate::test_support::{
    gson_library, jopt_simple_library, logging_library, write_test_zip, LauncherDirGuard,
};
use crate::utils::integrity::{HashKind, TargetDownload};
use serde_json::json;
use std::collections::HashSet;
use std::fs as std_fs;
use std::path::PathBuf;

fn manifest_1_18_2() -> serde_json::Value {
    let lwjgl = serde_json::json!({
        "name": "org.lwjgl:lwjgl:3.2.2",
        "downloads": {
            "artifact": {
                "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar",
                "sha1": "8ad6294407e15780b43e84929c40e4c5e997972e",
                "size": 321900,
                "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar"
            }
        },
        "rules": [
            { "action": "allow" },
            { "action": "disallow", "os": { "name": "osx" } }
        ]
    });
    let lwjgl_natives = serde_json::json!({
        "name": "org.lwjgl:lwjgl:3.2.2",
        "downloads": {
            "artifact": {
                "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar",
                "sha1": "8ad6294407e15780b43e84929c40e4c5e997972e",
                "size": 321900,
                "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar"
            },
            "classifiers": {
                "natives-linux": {
                    "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-linux.jar",
                    "sha1": "ae7976827ca2a3741f6b9a843a89bacd637af350",
                    "size": 124776,
                    "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-linux.jar"
                },
                "natives-windows": {
                    "path": "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-windows.jar",
                    "sha1": "05359f3aa50d36352815fc662ea73e1c00d22170",
                    "size": 279593,
                    "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-natives-windows.jar"
                }
            }
        },
        "natives": {
            "linux": "natives-linux",
            "windows": "natives-windows"
        },
        "rules": [
            { "action": "allow" },
            { "action": "disallow", "os": { "name": "osx" } }
        ]
    });
    let text2speech = serde_json::json!({
        "name": "com.mojang:text2speech:1.12.4",
        "downloads": {
            "artifact": {
                "path": "com/mojang/text2speech/1.12.4/text2speech-1.12.4.jar",
                "sha1": "1f618f522dbdd93218c270bcfd8f8dd84be31717",
                "size": 12874,
                "url": "https://libraries.minecraft.net/com/mojang/text2speech/1.12.4/text2speech-1.12.4.jar"
            },
            "classifiers": {
                "natives-linux": {
                    "path": "com/mojang/text2speech/1.12.4/text2speech-1.12.4-natives-linux.jar",
                    "sha1": "9571b1360a268311d7fa625614186965914f0215",
                    "size": 7833,
                    "url": "https://libraries.minecraft.net/com/mojang/text2speech/1.12.4/text2speech-1.12.4-natives-linux.jar"
                },
                "natives-windows": {
                    "path": "com/mojang/text2speech/1.12.4/text2speech-1.12.4-natives-windows.jar",
                    "sha1": "7e37c535186a058d730ec03491182fae2efb57be",
                    "size": 81379,
                    "url": "https://libraries.minecraft.net/com/mojang/text2speech/1.12.4/text2speech-1.12.4-natives-windows.jar"
                }
            }
        },
        "extract": { "exclude": ["META-INF/"] },
        "natives": {
            "linux": "natives-linux",
            "windows": "natives-windows"
        }
    });
    serde_json::json!({
        "id": "1.18.2",
        "downloads": {
            "client": {
                "sha1": "2e9a3e3107cca00d6bc9c97bf7d149cae163ef21",
                "size": 20259661,
                "url": "https://piston-data.mojang.com/v1/objects/2e9a3e3107cca00d6bc9c97bf7d149cae163ef21/client.jar"
            }
        },
        "libraries": [
            logging_library(),
            jopt_simple_library(),
            gson_library(),
            lwjgl,
            lwjgl_natives,
            text2speech
        ],
        "assetIndex": {
            "id": "1.18",
            "sha1": "d31a2e85ae149dd1b1a7070b22cb8887892fda6c",
            "size": 348724,
            "url": "https://piston-meta.mojang.com/v1/packages/d31a2e85ae149dd1b1a7070b22cb8887892fda6c/1.18.json",
            "totalSize": 468892705
        },
        "assets": "1.18",
        "mainClass": "net.minecraft.client.main.Main"
    })
}

#[test]
fn collect_library_targets_includes_regular_libraries() {
    let manifest: VersionDetailsManifest = serde_json::from_value(manifest_1_18_2()).unwrap();
    let targets = collect_library_targets(&manifest).expect("таргеты библиотек");
    let rel_paths: Vec<String> = targets
        .iter()
        .map(|t| t.rel_path.to_string_lossy().into_owned())
        .collect();

    for rel in [
        "libraries/com/mojang/logging/1.0.0/logging-1.0.0.jar",
        "libraries/net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar",
        "libraries/com/google/code/gson/gson/2.8.9/gson-2.8.9.jar",
        "libraries/com/mojang/text2speech/1.12.4/text2speech-1.12.4.jar",
    ] {
        assert!(
            rel_paths.contains(&rel.to_string()),
            "нет таргета {}: {:?}",
            rel,
            rel_paths
        );
    }

    let jopt = targets
        .iter()
        .find(|t| {
            t.rel_path.as_os_str()
                == "libraries/net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar"
        })
        .unwrap();
    assert_eq!(jopt.hash, "4fdac2fbe92dfad86aa6e9301736f6b4342a3f5c");
    assert!(matches!(jopt.hash_kind, HashKind::Sha1));
    assert!(matches!(
        &jopt.download,
        TargetDownload::Url(url)
            if url.as_str() == "https://libraries.minecraft.net/net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar"
    ));

    let lwjgl_jar = "libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar";
    match get_current_os() {
        "osx" => {
            assert!(!rel_paths.iter().any(|p| p.contains("org/lwjgl")));
            assert_eq!(rel_paths.len(), 4);
        }
        os => {
            let suffix = if os == "windows" {
                "natives-windows"
            } else {
                "natives-linux"
            };
            assert_eq!(
                rel_paths.iter().filter(|p| p.as_str() == lwjgl_jar).count(),
                1,
                "lwjgl задублирован: {:?}",
                rel_paths
            );
            assert!(rel_paths.contains(&format!(
                "libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-{suffix}.jar"
            )));
            assert!(rel_paths.contains(&format!(
                "libraries/com/mojang/text2speech/1.12.4/text2speech-1.12.4-{suffix}.jar"
            )));
            assert_eq!(rel_paths.len(), 7);
        }
    }
}

#[test]
fn library_targets_error_on_url_without_sha1() {
    let mut value = manifest_1_18_2();
    value["libraries"][2]["downloads"]["artifact"]["sha1"] = json!("");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let error = collect_library_targets(&manifest)
        .expect_err("библиотека с url, но без SHA1 должна давать явную ошибку");

    assert!(
        error.to_string().contains("SHA1"),
        "ошибка должна называть отсутствующий хеш: {error}"
    );
}

#[test]
fn library_targets_error_on_native_classifier_without_sha1() {
    if get_current_os() == "osx" {
        return;
    }
    let suffix = if get_current_os() == "windows" {
        "natives-windows"
    } else {
        "natives-linux"
    };
    let mut value = manifest_1_18_2();
    value["libraries"][5]["downloads"]["classifiers"][suffix]["sha1"] = json!("");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let error = collect_library_targets(&manifest)
        .expect_err("natives-классификатор без SHA1 должен давать явную ошибку");

    assert!(
        error.to_string().contains("SHA1"),
        "ошибка должна называть отсутствующий хеш: {error}"
    );
}

#[test]
fn natives_target_without_url_is_skipped_like_regular_artifact() {
    if get_current_os() == "osx" {
        return;
    }
    let suffix = if get_current_os() == "windows" {
        "natives-windows"
    } else {
        "natives-linux"
    };
    let mut value = manifest_1_18_2();
    value["libraries"][4]["downloads"]["classifiers"][suffix]["url"] = json!("");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let targets = collect_library_targets(&manifest).expect("таргеты библиотек");
    let natives_rel = format!("libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-{suffix}.jar");
    assert!(
        !targets
            .iter()
            .any(|target| target.rel_path.to_string_lossy() == natives_rel),
        "natives-артефакт без URL не должен становиться таргетом: {:?}",
        targets
            .iter()
            .map(|target| target.rel_path.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn library_targets_reject_traversal_artifact_path() {
    let mut value = manifest_1_18_2();
    value["libraries"][5]["downloads"]["artifact"]["path"] = json!("../evil/text2speech.jar");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let error = collect_library_targets(&manifest)
        .expect_err("путь библиотеки с обходом каталога должен отклоняться");

    assert!(
        error.to_string().contains("пути библиотеки"),
        "ошибка должна называть проблему пути: {error}"
    );
}

#[test]
fn client_jar_target_rejects_traversal_manifest_id() {
    let mut value = manifest_1_18_2();
    value["id"] = json!("../../evil");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let error = collect_client_jar_target(&manifest)
        .expect_err("id версии с обходом пути должен отклоняться");

    assert!(
        error.to_string().contains("id версии"),
        "ошибка должна называть проблему id: {error}"
    );
}

#[test]
fn asset_index_target_rejects_traversal_id() {
    let mut value = manifest_1_18_2();
    value["assetIndex"]["id"] = json!("../../../evil");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let error = collect_asset_index_target(&manifest)
        .expect_err("id индекса ресурсов с обходом пути должен отклоняться");

    assert!(
        error.to_string().contains("индекса ресурсов"),
        "ошибка должна называть проблему id индекса: {error}"
    );
}

#[test]
fn natives_to_extract_includes_only_native_jars_without_duplicates() {
    let manifest: VersionDetailsManifest = serde_json::from_value(manifest_1_18_2()).unwrap();

    let natives = collect_natives_to_extract(&manifest).expect("список natives");

    let rel_paths: Vec<String> = natives
        .iter()
        .map(|(rel, _)| rel.to_string_lossy().into_owned())
        .collect();
    let unique: HashSet<&String> = rel_paths.iter().collect();
    assert_eq!(
        unique.len(),
        rel_paths.len(),
        "дубликаты путей недопустимы: {rel_paths:?}"
    );

    if get_current_os() == "osx" {
        assert!(
                rel_paths.is_empty(),
                "на osx ни один артефакт не распаковывается: natives map без osx-ключа не даёт распаковку main jar: {rel_paths:?}"
            );
        return;
    }

    let suffix = if get_current_os() == "windows" {
        "natives-windows"
    } else {
        "natives-linux"
    };
    let natives_classifier = format!("libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2-{suffix}.jar");
    let text2speech_classifier =
        format!("libraries/com/mojang/text2speech/1.12.4/text2speech-1.12.4-{suffix}.jar");

    assert!(
        rel_paths.contains(&natives_classifier),
        "natives-классификатор lwjgl должен распаковываться: {rel_paths:?}"
    );
    assert!(
        rel_paths.contains(&text2speech_classifier),
        "natives-классификатор text2speech должен распаковываться: {rel_paths:?}"
    );
    for main in [
        "libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar",
        "libraries/com/mojang/text2speech/1.12.4/text2speech-1.12.4.jar",
        "libraries/com/mojang/logging/1.0.0/logging-1.0.0.jar",
        "libraries/net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar",
        "libraries/com/google/code/gson/gson/2.8.9/gson-2.8.9.jar",
    ] {
        assert!(
            !rel_paths.contains(&main.to_string()),
            "main-артефакт без natives в имени не должен распаковываться: {main}"
        );
    }
    assert_eq!(
        rel_paths
            .iter()
            .filter(|p| p.as_str() == natives_classifier)
            .count(),
        1,
        "пара lwjgl-записей с одинаковым путём распаковывается один раз"
    );
}

#[test]
fn natives_to_extract_rejects_traversal_path() {
    let os = get_current_os();
    let mut value = manifest_1_18_2();
    value["libraries"][5]["natives"][os] = json!(format!("natives-{os}"));
    value["libraries"][5]["downloads"]["classifiers"][format!("natives-{os}")]["path"] =
        json!("../evil/natives.jar");
    let manifest: VersionDetailsManifest = serde_json::from_value(value).unwrap();

    let error = collect_natives_to_extract(&manifest)
        .expect_err("natives-путь с обходом каталога должен отклоняться");

    assert!(
        error.to_string().contains("пути библиотеки"),
        "ошибка должна называть проблему пути: {error}"
    );
}

#[tokio::test]
async fn extract_natives_unpacks_native_files_from_jars() {
    let dir = LauncherDirGuard::acquire("natives_extract").await;
    let base = dir.project_dir("Cordelia");

    write_test_zip(
        &base.join("libraries/lwjgl/lwjgl-natives.jar"),
        &[
            ("org/lwjgl/lwjgl.dll", b"win dll bytes".as_slice()),
            ("liblwjgl.so", b"so bytes".as_slice()),
            ("META-INF/MANIFEST.MF", b"manifest".as_slice()),
            ("README.txt", b"not native".as_slice()),
        ],
    );
    write_test_zip(
        &base.join("libraries/t2s/t2s-natives.jar"),
        &[("libt2s.dylib", b"dylib bytes".as_slice())],
    );

    extract_natives(
        &base,
        vec![
            (PathBuf::from("libraries/lwjgl/lwjgl-natives.jar"), None),
            (
                PathBuf::from("libraries/t2s/t2s-natives.jar"),
                Some(vec!["META-INF/".to_string()]),
            ),
        ],
        "1.18.2",
    )
    .await
    .expect("распаковка natives");

    let natives = base.join("natives");
    assert_eq!(
        std_fs::read(natives.join("lwjgl.dll")).unwrap(),
        b"win dll bytes"
    );
    assert_eq!(
        std_fs::read(natives.join("liblwjgl.so")).unwrap(),
        b"so bytes"
    );
    assert_eq!(
        std_fs::read(natives.join("libt2s.dylib")).unwrap(),
        b"dylib bytes"
    );
    assert!(!natives.join("README.txt").exists());
    assert!(!natives.join("MANIFEST.MF").exists());
}

#[tokio::test]
async fn natives_reextracted_when_project_version_changes() {
    let dir = LauncherDirGuard::acquire("natives_version_change").await;
    let base = dir.project_dir("Cordelia");

    write_test_zip(
        &base.join("libraries/lwjgl-3.2.2-natives.jar"),
        &[("liblwjgl.so", b"lwjgl 3.2.2".as_slice())],
    );
    extract_natives(
        &base,
        vec![(PathBuf::from("libraries/lwjgl-3.2.2-natives.jar"), None)],
        "1.18.2",
    )
    .await
    .expect("распаковка natives 1.18.2");

    assert_eq!(
        std_fs::read(base.join("natives/liblwjgl.so")).unwrap(),
        b"lwjgl 3.2.2"
    );
    assert!(natives_match_version(&base.join("natives"), "1.18.2").await);
    assert!(!natives_match_version(&base.join("natives"), "1.20.1").await);

    write_test_zip(
        &base.join("libraries/lwjgl-3.3.3-natives.jar"),
        &[("liblwjgl.so", b"lwjgl 3.3.3".as_slice())],
    );
    extract_natives(
        &base,
        vec![(PathBuf::from("libraries/lwjgl-3.3.3-natives.jar"), None)],
        "1.20.1",
    )
    .await
    .expect("пере-распаковка natives 1.20.1");

    assert_eq!(
        std_fs::read(base.join("natives/liblwjgl.so")).unwrap(),
        b"lwjgl 3.3.3"
    );
    assert!(!base.join("natives/README.txt").exists());
    assert!(natives_match_version(&base.join("natives"), "1.20.1").await);
    assert!(!natives_match_version(&base.join("natives"), "1.18.2").await);
}

#[tokio::test]
async fn natives_match_version_false_for_legacy_install_without_marker() {
    let dir = LauncherDirGuard::acquire("natives_legacy_marker").await;
    let base = dir.project_dir("Cordelia");

    std_fs::create_dir_all(base.join("natives")).unwrap();
    std_fs::write(base.join("natives/liblwjgl.so"), b"old").unwrap();

    assert!(!natives_match_version(&base.join("natives"), "1.18.2").await);
}

#[tokio::test]
async fn extract_natives_failure_wipes_dir_and_retry_recovers() {
    let dir = LauncherDirGuard::acquire("natives_fail_retry").await;
    let base = dir.project_dir("Cordelia");

    write_test_zip(
        &base.join("libraries/good.jar"),
        &[("libgood.so", b"good".as_slice())],
    );
    std_fs::create_dir_all(base.join("natives")).unwrap();
    std_fs::write(base.join("natives/stale.dll"), b"stale").unwrap();

    let result = extract_natives(
        &base,
        vec![
            (PathBuf::from("libraries/good.jar"), None),
            (PathBuf::from("libraries/missing.jar"), None),
        ],
        "1.18.2",
    )
    .await;

    assert!(result.is_err(), "недоступный jar должен ронять распаковку");
    let natives_clean = std_fs::read_dir(base.join("natives"))
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(true);
    assert!(
        natives_clean,
        "после сбоя папка natives должна быть пуста для чистой повторной попытки"
    );

    extract_natives(
        &base,
        vec![(PathBuf::from("libraries/good.jar"), None)],
        "1.18.2",
    )
    .await
    .expect("повторная распаковка после сбоя");

    assert_eq!(
        std_fs::read(base.join("natives/libgood.so")).unwrap(),
        b"good"
    );
}

#[test]
fn library_selection_matrix_matches_arch() {
    let cases: Vec<(&str, &str, &str, bool)> = vec![
        (
            "windows",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-windows",
            true,
        ),
        (
            "windows",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-windows-x86",
            false,
        ),
        (
            "windows",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-windows-arm64",
            false,
        ),
        (
            "windows",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-linux",
            false,
        ),
        (
            "windows",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-macos",
            false,
        ),
        (
            "windows",
            "x86_64",
            "io.netty:netty:4.1.82:linux-x86_64",
            false,
        ),
        (
            "windows",
            "x86_64",
            "io.netty:netty:4.2.16:osx-x86_64",
            false,
        ),
        (
            "windows",
            "x86",
            "org.lwjgl:lwjgl:3.3.1:natives-windows-x86",
            true,
        ),
        (
            "windows",
            "x86",
            "org.lwjgl:lwjgl:3.3.1:natives-windows",
            false,
        ),
        (
            "windows",
            "aarch64",
            "org.lwjgl:lwjgl:3.3.1:natives-windows-arm64",
            true,
        ),
        (
            "windows",
            "aarch64",
            "org.lwjgl:lwjgl:3.3.1:natives-windows",
            false,
        ),
        (
            "linux",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-linux",
            true,
        ),
        (
            "linux",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-windows",
            false,
        ),
        (
            "linux",
            "x86_64",
            "io.netty:netty:4.1.82:linux-x86_64",
            true,
        ),
        (
            "linux",
            "x86_64",
            "io.netty:netty:4.1.82:linux-aarch_64",
            false,
        ),
        (
            "linux",
            "aarch64",
            "org.lwjgl:lwjgl:3.3.1:natives-linux",
            false,
        ),
        (
            "linux",
            "aarch64",
            "org.lwjgl:lwjgl:3.3.1:natives-linux-arm64",
            true,
        ),
        (
            "linux",
            "aarch64",
            "io.netty:netty:4.1.82:linux-aarch_64",
            true,
        ),
        ("osx", "x86_64", "org.lwjgl:lwjgl:3.3.1:natives-macos", true),
        (
            "osx",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-macos-arm64",
            false,
        ),
        ("osx", "x86_64", "io.netty:netty:4.2.16:osx-x86_64", true),
        (
            "osx",
            "aarch64",
            "org.lwjgl:lwjgl:3.3.1:natives-macos-arm64",
            true,
        ),
        (
            "osx",
            "aarch64",
            "org.lwjgl:lwjgl:3.3.1:natives-macos",
            false,
        ),
        ("osx", "aarch64", "io.netty:netty:4.2.16:osx-aarch_64", true),
        ("osx", "aarch64", "io.netty:netty:4.2.16:osx-x86_64", false),
        ("windows", "x86_64", "org.lwjgl:lwjgl:3.2.2", true),
        ("linux", "x86_64", "com.mojang:text2speech:1.12.4", true),
        (
            "windows",
            "x86_64",
            "org.lwjgl:lwjgl:3.3.1:natives-freebsd",
            false,
        ),
        ("linux", "x86_64", "org.lwjgl:lwjgl:3.3.1:javadoc", true),
    ];
    for (os, arch, name, expected) in cases {
        assert_eq!(
            should_download_library_for(name, os, arch),
            expected,
            "{name} на {os}/{arch}"
        );
    }
}

fn new_scheme_lwjgl(classifier: &str, os_rule: &str) -> serde_json::Value {
    json!({
        "name": format!("org.lwjgl:lwjgl:3.3.1:{classifier}"),
        "downloads": {
            "artifact": {
                "path": format!("org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-{classifier}.jar"),
                "sha1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "size": 1000,
                "url": format!("https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-{classifier}.jar")
            }
        },
        "rules": [{ "action": "allow", "os": { "name": os_rule } }]
    })
}

fn netty_epoll(classifier: &str) -> serde_json::Value {
    json!({
        "name": format!("io.netty:netty-transport-native-epoll:4.1.82.Final:{classifier}"),
        "downloads": {
            "artifact": {
                "path": format!("io/netty/netty-transport-native-epoll/4.1.82.Final/netty-transport-native-epoll-4.1.82.Final-{classifier}.jar"),
                "sha1": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "size": 1000,
                "url": format!("https://libraries.minecraft.net/io/netty/netty-transport-native-epoll/4.1.82.Final/netty-transport-native-epoll-4.1.82.Final-{classifier}.jar")
            }
        },
        "rules": [{ "action": "allow", "os": { "name": "linux" } }]
    })
}

fn manifest_1_20_1_new_scheme() -> serde_json::Value {
    json!({
        "id": "1.20.1",
        "downloads": {
            "client": {
                "sha1": "2e9a3e3107cca00d6bc9c97bf7d149cae163ef21",
                "size": 1,
                "url": "https://example.invalid/client.jar"
            }
        },
        "libraries": [
            json!({
                "name": "org.lwjgl:lwjgl:3.3.1",
                "downloads": {
                    "artifact": {
                        "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar",
                        "sha1": "cccccccccccccccccccccccccccccccccccccccc",
                        "size": 1000,
                        "url": "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar"
                    }
                }
            }),
            new_scheme_lwjgl("natives-windows", "windows"),
            new_scheme_lwjgl("natives-windows-arm64", "windows"),
            new_scheme_lwjgl("natives-windows-x86", "windows"),
            new_scheme_lwjgl("natives-linux", "linux"),
            new_scheme_lwjgl("natives-macos", "osx"),
            new_scheme_lwjgl("natives-macos-arm64", "osx"),
            netty_epoll("linux-x86_64"),
            netty_epoll("linux-aarch_64")
        ],
        "assetIndex": {
            "id": "5",
            "sha1": "d31a2e85ae149dd1b1a7070b22cb8887892fda6c",
            "size": 1,
            "url": "https://example.invalid/5.json",
            "totalSize": 1
        },
        "assets": "5",
        "mainClass": "net.minecraft.client.main.Main"
    })
}

#[test]
fn new_scheme_manifest_downloads_and_extracts_only_matching_arch() {
    let manifest: VersionDetailsManifest =
        serde_json::from_value(manifest_1_20_1_new_scheme()).unwrap();

    let expected_lwjgl = match (get_current_os(), get_arch_label()) {
        ("windows", "x86") => "natives-windows-x86",
        ("windows", "aarch64") => "natives-windows-arm64",
        ("windows", _) => "natives-windows",
        ("osx", "aarch64") => "natives-macos-arm64",
        ("osx", _) => "natives-macos",
        ("linux", _) => "natives-linux",
        other => panic!("неожиданная платформа тестового хоста: {other:?}"),
    };
    let expected_netty = match (get_current_os(), get_arch_label()) {
        ("linux", "x86_64") => Some("linux-x86_64"),
        ("linux", "aarch64") => Some("linux-aarch_64"),
        _ => None,
    };

    let targets = collect_library_targets(&manifest).expect("таргеты библиотек");
    let rel_paths: Vec<&str> = targets
        .iter()
        .map(|t| t.rel_path.to_str().unwrap())
        .collect();

    let lwjgl_variants: Vec<&str> = rel_paths
        .iter()
        .filter(|p| p.contains("lwjgl-3.3.1-natives-"))
        .copied()
        .collect();
    assert_eq!(
        lwjgl_variants.len(),
        1,
        "должен выбираться ровно один вариант natives под текущую платформу: {rel_paths:?}"
    );
    assert!(
        lwjgl_variants[0].contains(expected_lwjgl),
        "выбран неверный вариант: {lwjgl_variants:?}, ожидался {expected_lwjgl}"
    );
    assert!(
        rel_paths
            .iter()
            .any(|p| p.ends_with("org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar")),
        "основной jar lwjgl должен загружаться: {rel_paths:?}"
    );

    let netty_variants: Vec<&str> = rel_paths
        .iter()
        .filter(|p| p.contains("netty-transport-native-epoll"))
        .copied()
        .collect();
    match expected_netty {
        Some(classifier) => {
            assert_eq!(
                netty_variants.len(),
                1,
                "на linux нужен только совпадающий по архитектуре netty: {netty_variants:?}"
            );
            assert!(netty_variants[0].contains(classifier));
        }
        None => assert!(
            netty_variants.is_empty(),
            "вне linux netty-epoll не загружается: {netty_variants:?}"
        ),
    }

    let natives = collect_natives_to_extract(&manifest).expect("список natives");
    let natives_paths: Vec<&str> = natives
        .iter()
        .map(|(rel, _)| rel.to_str().unwrap())
        .collect();
    assert_eq!(
        natives_paths.len(),
        1,
        "распаковывается только совпадающий по архитектуре jar: {natives_paths:?}"
    );
    assert!(natives_paths[0].contains(expected_lwjgl));
}

#[tokio::test]
async fn extract_natives_flattens_arch_subdir_layout() {
    let dir = LauncherDirGuard::acquire("natives_subdir_layout").await;
    let base = dir.project_dir("Cordelia");

    write_test_zip(
        &base.join("libraries/lwjgl/lwjgl-natives.jar"),
        &[("linux/x64/org/lwjgl/liblwjgl.so", b"x64 so".as_slice())],
    );

    extract_natives(
        &base,
        vec![(PathBuf::from("libraries/lwjgl/lwjgl-natives.jar"), None)],
        "1.20.1",
    )
    .await
    .expect("распаковка jar с арх-подпапками новой схемы");

    assert_eq!(
        std_fs::read(base.join("natives/liblwjgl.so")).unwrap(),
        b"x64 so"
    );
}

#[tokio::test]
async fn extract_natives_errors_on_name_collision_instead_of_silent_overwrite() {
    let dir = LauncherDirGuard::acquire("natives_name_collision").await;
    let base = dir.project_dir("Cordelia");

    write_test_zip(
        &base.join("libraries/lwjgl/lwjgl-natives-windows.jar"),
        &[("windows/x64/org/lwjgl/lwjgl.dll", b"x64 dll".as_slice())],
    );
    write_test_zip(
        &base.join("libraries/lwjgl/lwjgl-natives-windows-x86.jar"),
        &[("windows/x86/org/lwjgl/lwjgl.dll", b"x86 dll".as_slice())],
    );

    let error = extract_natives(
        &base,
        vec![
            (
                PathBuf::from("libraries/lwjgl/lwjgl-natives-windows.jar"),
                None,
            ),
            (
                PathBuf::from("libraries/lwjgl/lwjgl-natives-windows-x86.jar"),
                None,
            ),
        ],
        "1.20.1",
    )
    .await
    .expect_err("коллизия lwjgl.dll из разных вариантов должна давать явную ошибку");

    assert!(
        error.to_string().contains("Конфликт имён natives"),
        "ошибка должна называть конфликт: {error}"
    );
    let natives_clean = std_fs::read_dir(base.join("natives"))
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(true);
    assert!(
        natives_clean,
        "после сбоя папка natives должна быть пуста для чистой повторной попытки"
    );
}

#[test]
fn library_artifact_target_builds_target_and_marks_queued() {
    let artifact = Artifact {
        path: "org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar".to_string(),
        sha1: "8ad6294407e15780b43e84929c40e4c5e997972e".to_string(),
        size: 1,
        url: "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar".to_string(),
    };
    let mut queued = HashSet::new();

    let target = library_artifact_target(
        &artifact,
        "org.lwjgl:lwjgl:3.2.2",
        "в манифесте нет SHA1 хеша",
        &mut queued,
    )
    .expect("валидный артефакт")
    .expect("новый артефакт даёт таргет");

    assert_eq!(
        target.rel_path,
        PathBuf::from("libraries/org/lwjgl/lwjgl/3.2.2/lwjgl-3.2.2.jar")
    );
    assert_eq!(target.hash, artifact.sha1);
    assert!(matches!(target.hash_kind, HashKind::Sha1));
    assert!(matches!(
        &target.download,
        TargetDownload::Url(url) if url == &artifact.url
    ));
    assert!(queued.contains(&target.rel_path));
}

#[test]
fn library_artifact_target_skips_empty_url_and_duplicate_path() {
    let mut artifact = Artifact {
        path: "org/example/lib/1/lib-1.jar".to_string(),
        sha1: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
        size: 1,
        url: String::new(),
    };
    let mut queued = HashSet::new();

    let skipped = library_artifact_target(
        &artifact,
        "org.example:lib:1",
        "в манифесте нет SHA1 хеша",
        &mut queued,
    )
    .expect("пустой url не ошибка");
    assert!(skipped.is_none());
    assert!(queued.is_empty());

    artifact.url = "https://example.test/lib-1.jar".to_string();
    let first = library_artifact_target(
        &artifact,
        "org.example:lib:1",
        "в манифесте нет SHA1 хеша",
        &mut queued,
    )
    .expect("первый артефакт");
    assert!(first.is_some(), "артефакт с url должен попасть в таргеты");

    let duplicate = library_artifact_target(
        &artifact,
        "org.example:lib:1",
        "в манифесте нет SHA1 хеша",
        &mut queued,
    )
    .expect("дубликат не ошибка");
    assert!(duplicate.is_none(), "тот же путь не должен попадать дважды");
}

#[test]
fn library_artifact_target_rejects_missing_sha1_with_callers_text() {
    let artifact = Artifact {
        path: "org/example/lib/1/lib-1.jar".to_string(),
        sha1: String::new(),
        size: 1,
        url: "https://example.test/lib-1.jar".to_string(),
    };
    let mut queued = HashSet::new();

    let artifact_error = library_artifact_target(
        &artifact,
        "org.example:lib:1",
        "в манифесте нет SHA1 хеша",
        &mut queued,
    )
    .expect_err("пустой SHA1 недопустим");
    assert_eq!(
        artifact_error.to_string(),
        "Не удалось обработать манифест: У библиотеки org.example:lib:1 в манифесте нет SHA1 хеша"
    );

    let native_error = library_artifact_target(
        &artifact,
        "org.example:lib:1",
        "нет SHA1 хеша у natives-артефакта",
        &mut queued,
    )
    .expect_err("пустой SHA1 natives недопустим");
    assert_eq!(
        native_error.to_string(),
        "Не удалось обработать манифест: У библиотеки org.example:lib:1 нет SHA1 хеша у natives-артефакта"
    );
}

#[test]
fn library_artifact_target_rejects_unsafe_path_before_sha1() {
    let artifact = Artifact {
        path: "../evil/lib-1.jar".to_string(),
        sha1: String::new(),
        size: 1,
        url: "https://example.test/lib-1.jar".to_string(),
    };
    let mut queued = HashSet::new();

    let error = library_artifact_target(
        &artifact,
        "org.example:lib:1",
        "в манифесте нет SHA1 хеша",
        &mut queued,
    )
    .expect_err("обход каталога должен отклоняться раньше проверки SHA1");

    assert!(
        error.to_string().contains("пути библиотеки"),
        "ошибка должна называть проблему пути: {error}"
    );
}

mod extract_natives_phase_tests {
    use super::{extract_natives_phase, NATIVES_VERSION_MARKER, PHASE_NATIVES};
    use crate::test_support::LauncherDirGuard;
    use crate::utils::step_events::test_capture;
    use crate::utils::step_events::test_capture::{assert_single_terminal, TerminalExpectation};
    use crate::utils::step_events::{StepChannel, StepEvent};
    use std::path::PathBuf;

    fn failed_message(channel: StepChannel) -> Option<String> {
        test_capture::captured()
            .into_iter()
            .find_map(|(event_channel, event)| match event {
                StepEvent::Failed { id, message }
                    if event_channel == channel && id.as_str() == PHASE_NATIVES.id =>
                {
                    Some(message)
                }
                _ => None,
            })
    }

    #[tokio::test]
    async fn launch_channel_skips_when_natives_match_version() {
        let dir = LauncherDirGuard::acquire("natives_phase_skip").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");
        std::fs::create_dir_all(base.join("natives")).expect("каталог natives");
        std::fs::write(base.join("natives").join(NATIVES_VERSION_MARKER), "1.20.1")
            .expect("маркер версии natives");

        extract_natives_phase(
            StepChannel::Launch,
            &base,
            vec![(PathBuf::from("libraries/missing.jar"), None)],
            "1.20.1",
        )
        .await
        .expect("совпадающий маркер версии пропускает распаковку");

        assert_single_terminal(
            PHASE_NATIVES.id,
            Some(StepChannel::Launch),
            TerminalExpectation::Finished { skipped: true },
        );
    }

    #[tokio::test]
    async fn launch_channel_fails_step_with_error_text() {
        let dir = LauncherDirGuard::acquire("natives_phase_launch_fail").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");

        let error = extract_natives_phase(
            StepChannel::Launch,
            &base,
            vec![(PathBuf::from("libraries/missing.jar"), None)],
            "1.20.1",
        )
        .await
        .expect_err("отсутствующий jar должен ронять фазу");

        assert_single_terminal(
            PHASE_NATIVES.id,
            Some(StepChannel::Launch),
            TerminalExpectation::Failed,
        );
        assert_eq!(
            failed_message(StepChannel::Launch),
            Some(error.to_string()),
            "шаг launch сообщает подробный текст ошибки"
        );
    }

    #[tokio::test]
    async fn integrity_channel_reports_generic_failure_and_total() {
        let dir = LauncherDirGuard::acquire("natives_phase_integrity_fail").await;
        let _capture = test_capture::CaptureGuard::new();
        let base = dir.project_dir("Cordelia");

        let error = extract_natives_phase(
            StepChannel::Integrity,
            &base,
            vec![(PathBuf::from("libraries/missing.jar"), None)],
            "1.20.1",
        )
        .await
        .expect_err("отсутствующий jar должен возвращать ошибку вызывающему");

        assert!(
            error.to_string().contains("JAR файл не существует"),
            "ошибка должна сохранять причину: {error}"
        );
        assert_single_terminal(
            PHASE_NATIVES.id,
            Some(StepChannel::Integrity),
            TerminalExpectation::Failed,
        );
        assert_eq!(
            failed_message(StepChannel::Integrity).as_deref(),
            Some("Не удалось распаковать нативные библиотеки")
        );
        assert!(
            test_capture::captured().iter().any(|(channel, event)| {
                *channel == StepChannel::Integrity
                    && matches!(
                        event,
                        StepEvent::Progress { id, current: 0, total: 1 }
                            if id.as_str() == PHASE_NATIVES.id
                    )
            }),
            "integrity-шаг выставляет total 1 до распаковки"
        );
    }
}
