use std::path::{Path, PathBuf};

use crate::minecraft::mod_loader::manifest::{Metadata, VersionList, Versioning};
use crate::minecraft::vanilla::structs::VersionDetailsManifest;

pub fn loader_metadata(versions: &[&str]) -> Metadata {
    let latest = versions
        .last()
        .map(|v| (*v).to_string())
        .unwrap_or_default();
    Metadata {
        versioning: Versioning {
            latest: latest.clone(),
            release: latest,
            versions: VersionList {
                version_list: versions.iter().map(|v| (*v).to_string()).collect(),
            },
        },
    }
}

pub fn loader_manifest(
    id: &str,
    main_class: &str,
    inherits_from: &str,
    arguments: serde_json::Value,
    libraries: serde_json::Value,
) -> serde_json::Value {
    let omit_arguments = arguments.is_null();
    let mut manifest = serde_json::json!({
        "id": id,
        "time": "2023-01-01T00:00:00+00:00",
        "releaseTime": "2023-01-01T00:00:00+00:00",
        "type": "release",
        "mainClass": main_class,
        "inheritsFrom": inherits_from,
        "arguments": arguments,
        "libraries": libraries
    });
    if omit_arguments {
        if let Some(object) = manifest.as_object_mut() {
            object.remove("arguments");
        }
    }
    manifest
}

pub fn write_loader_manifest(
    root: &Path,
    file_stem: &str,
    manifest: &serde_json::Value,
) -> PathBuf {
    let path = root.join("manifest").join(format!("{file_stem}.json"));
    std::fs::create_dir_all(path.parent().expect("родительская директория"))
        .expect("создание каталога манифеста");
    std::fs::write(&path, manifest.to_string()).expect("запись манифеста лоадера");
    path
}

pub fn loader_manifest_json(
    version: &str,
    main_class: &str,
    libraries: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "id": format!("1.20.1-forge-{version}"),
        "time": "2023-01-01T00:00:00Z",
        "releaseTime": "2023-01-01T00:00:00Z",
        "type": "release",
        "mainClass": main_class,
        "inheritsFrom": "1.20.1",
        "libraries": libraries
    })
}

pub fn fabric_manifest_json(
    main_class: serde_json::Value,
    libraries: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "loader": {
            "separator": ".",
            "build": 1,
            "maven": "net.fabricmc:fabric-loader:0.16.9",
            "version": "0.16.9",
            "stable": true
        },
        "intermediary": {
            "maven": "net.fabricmc:intermediary:1.20.1",
            "version": "1.20.1",
            "stable": true
        },
        "launcherMeta": {
            "version": 1,
            "minJavaVersion": null,
            "libraries": {
                "common": libraries
            },
            "mainClass": main_class
        }
    })
}

pub fn version_manifest(libraries: serde_json::Value) -> VersionDetailsManifest {
    serde_json::from_value(serde_json::json!({
        "id": "1.18.2",
        "downloads": {
            "client": {
                "sha1": "2e9a3e3107cca00d6bc9c97bf7d149cae163ef21",
                "size": 1,
                "url": "https://example.invalid/client.jar"
            }
        },
        "libraries": libraries,
        "assetIndex": {
            "id": "1.18",
            "sha1": "d31a2e85ae149dd1b1a7070b22cb8887892fda6c",
            "size": 1,
            "url": "https://example.invalid/1.18.json",
            "totalSize": 1
        },
        "assets": "1.18",
        "mainClass": "net.minecraft.client.main.Main"
    }))
    .expect("манифест версии")
}

pub fn other_os() -> String {
    if crate::utils::env_info::get_current_os() == "windows" {
        "linux".to_string()
    } else {
        "windows".to_string()
    }
}
