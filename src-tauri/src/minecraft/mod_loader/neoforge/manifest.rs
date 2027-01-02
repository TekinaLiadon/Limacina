use std::collections::BTreeMap;

use crate::minecraft::mod_loader::manifest::{LoaderDef, LoaderIndex, Metadata};

const NEOFORGE_METADATA_URL: &str =
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
const NEOFORGE_CACHE_FILE: &str = "neoforge.json";

pub(crate) const NEOFORGE_MAVEN_BASE: &str = "https://maven.neoforged.net/releases";
pub(crate) const NEOFORGE_MANIFEST_PREFIX: &str = "neoforge";

pub(crate) static NEOFORGE: LoaderDef = LoaderDef {
    name: "NeoForge",
    metadata_url: NEOFORGE_METADATA_URL,
    cache_file: NEOFORGE_CACHE_FILE,
    maven_base: NEOFORGE_MAVEN_BASE,
    manifest_prefix: NEOFORGE_MANIFEST_PREFIX,
    group_versions: group_neoforge_versions,
    installer_url: neoforge_installer_url,
};

fn group_neoforge_versions(metadata: Metadata) -> LoaderIndex {
    let mut grouped_versions: LoaderIndex = BTreeMap::new();

    for v in metadata.versioning.versions.version_list {
        let parts: Vec<&str> = v.split('.').collect();
        let mc_version = match parts.as_slice() {
            [_, _, _] => neoforge_mc_version("1.", &parts[..2]),
            [_, _, _, _] => neoforge_mc_version("", &parts[..3]),
            _ => None,
        };
        if let Some(mc_version) = mc_version {
            grouped_versions
                .entry(mc_version)
                .or_default()
                .push(v.to_string());
        }
    }

    grouped_versions
}

fn neoforge_mc_version(prefix: &str, parts: &[&str]) -> Option<String> {
    let mut numbers = parts
        .iter()
        .map(|part| part.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?;
    if numbers.last() == Some(&0) {
        numbers.pop();
    }
    let version = numbers
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    Some(format!("{prefix}{version}"))
}

fn neoforge_installer_url(_mc_version: &str, v: &str) -> String {
    format!("{NEOFORGE_MAVEN_BASE}/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar")
}

#[cfg(test)]
mod tests;
