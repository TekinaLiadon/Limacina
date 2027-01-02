use anyhow::Result;
use std::path::PathBuf;

use crate::minecraft::structs::LibraryMod;
use crate::utils::env_info::{ensure_safe_relative_path, is_safe_relative_path};
use crate::utils::errors::LauncherError;

struct MavenCoord {
    group_path: String,
    artifact_id: String,
    version: String,
    classifier: Option<String>,
    extension: String,
}

impl MavenCoord {
    fn file_name(&self) -> String {
        let base = format!("{}-{}", self.artifact_id, self.version);
        match &self.classifier {
            Some(classifier) => format!("{base}-{classifier}.{}", self.extension),
            None => format!("{base}.{}", self.extension),
        }
    }

    fn relative(&self) -> String {
        format!(
            "{}/{}/{}/{}",
            self.group_path,
            self.artifact_id,
            self.version,
            self.file_name()
        )
    }

    fn rel_path(&self) -> PathBuf {
        PathBuf::from(self.relative())
    }
}

fn parse_maven(coord: &str) -> Result<MavenCoord> {
    let invalid =
        || LauncherError::LoaderSetup(format!("Некорректная Maven-координата: {coord}")).into();

    let (body, extension) = match coord.split_once('@') {
        Some((body, ext)) if !ext.is_empty() => (body, ext.to_string()),
        Some(_) => return Err(invalid()),
        None => (coord, "jar".to_string()),
    };

    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return Err(invalid());
    }
    let (group_id, artifact_id, version, classifier) =
        (parts[0], parts[1], parts[2], parts.get(3).copied());
    if group_id.is_empty() || artifact_id.is_empty() || version.is_empty() {
        return Err(invalid());
    }
    if classifier.is_some_and(str::is_empty) {
        return Err(invalid());
    }

    let coord = MavenCoord {
        group_path: group_id.replace('.', "/"),
        artifact_id: artifact_id.to_string(),
        version: version.to_string(),
        classifier: classifier.map(str::to_string),
        extension,
    };
    if !coord.rel_path().to_str().is_some_and(is_safe_relative_path) {
        return Err(invalid());
    }

    Ok(coord)
}

fn parse_maven_checked(coord: &str) -> Result<MavenCoord> {
    parse_maven(coord).map_err(|e| {
        LauncherError::LoaderSetup(format!("Не удалось разобрать Maven-координату: {e:#}")).into()
    })
}

pub fn maven_to_path(name: &str) -> Result<PathBuf> {
    Ok(parse_maven_checked(name)?.rel_path())
}

pub fn maven_to_url(coord: &str, url: &str) -> Result<String> {
    Ok(format!("{url}/{}", parse_maven_checked(coord)?.relative()))
}

pub fn resolve_library_rel_path(name: &str, path: &str, what: &str) -> Result<PathBuf> {
    if path.is_empty() {
        return maven_to_path(name);
    }
    ensure_safe_relative_path(path, what)?;
    Ok(PathBuf::from(path))
}

pub fn library_rel_path(lib: &LibraryMod) -> Result<PathBuf> {
    resolve_library_rel_path(&lib.name, &lib.path, "пути библиотеки из манифеста").map_err(|e| {
        if lib.path.is_empty() {
            LauncherError::LoaderSetup(format!("Не удалось разобрать координату библиотеки: {e:#}"))
                .into()
        } else {
            LauncherError::LoaderSetup(format!(
                "Недопустимый путь библиотеки из манифеста: {}",
                lib.path
            ))
            .into()
        }
    })
}

#[cfg(test)]
mod tests;
