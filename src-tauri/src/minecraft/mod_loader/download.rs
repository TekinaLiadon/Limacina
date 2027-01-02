use anyhow::Result;
use std::path::PathBuf;

use crate::minecraft::mod_loader::utils::library_rel_path;
use crate::minecraft::structs::LibraryMod;
use crate::utils::integrity::IntegrityTarget;

pub fn library_targets(libraries: &[LibraryMod]) -> Result<Vec<IntegrityTarget>> {
    libraries
        .iter()
        .map(|lib| {
            Ok(IntegrityTarget::sha1_url(
                PathBuf::from("libraries").join(library_rel_path(lib)?),
                &lib.hash,
                lib.url.clone(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
