use crate::minecraft::{
    mod_loader::{
        fabric::structs::{FabricManifest, MainClass},
        utils::maven_to_url,
    },
    structs::{LibraryMod, VersionMod},
};
use crate::utils::errors::LauncherError;
use anyhow::Result;

fn loader_maven_url(coord: &str, maven_base: &str, what: &str) -> Result<String> {
    maven_to_url(coord, maven_base).map_err(|e| {
        LauncherError::LoaderSetup(format!("Не удалось определить URL {what}: {e:#}")).into()
    })
}

fn library_mod(name: String, url: String, hash: String, size: i64) -> LibraryMod {
    LibraryMod {
        name,
        path: String::new(),
        url,
        hash,
        size,
    }
}

pub fn transform_fabric_manifest(manifest_fabric: Vec<FabricManifest>) -> Result<Vec<VersionMod>> {
    let mut manifest: Vec<VersionMod> = Vec::new();

    for version in manifest_fabric {
        let mut library: Vec<LibraryMod> = Vec::new();
        let url = "https://maven.fabricmc.net";
        for common in version.launcher_meta.libraries.common {
            let maven_base = common
                .url
                .as_deref()
                .map(|base| base.trim_end_matches('/'))
                .filter(|base| !base.is_empty())
                .unwrap_or(url);
            let url_maven = loader_maven_url(&common.name, maven_base, "библиотеки Fabric")?;
            let lib = library_mod(
                common.name,
                url_maven,
                common.sha1.unwrap_or_default(),
                common.size.unwrap_or(1),
            );
            library.push(lib)
        }
        let url_intermediary = loader_maven_url(&version.intermediary.maven, url, "intermediary")?;
        let intermediary = library_mod(
            version.intermediary.maven,
            url_intermediary,
            String::new(),
            1,
        );
        library.push(intermediary);

        let main_class_client = match &version.launcher_meta.main_class {
            MainClass::AsString(s) => s.as_str(),
            MainClass::AsObject(data) => &data.client,
        };
        let data = VersionMod {
            url: loader_maven_url(&version.loader.maven, url, "загрузчика Fabric")?,
            id: version.loader.version,
            main_class: main_class_client.to_string(),
            library,
        };
        manifest.push(data);
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests;
