pub mod manifest;

use crate::minecraft::mod_loader::{config::VanillaClientJar, manifest::InstallerLoader};

pub(crate) static LOADER: InstallerLoader = InstallerLoader {
    def: &manifest::FORGE,
    client_jar: VanillaClientJar::Keep,
};

#[cfg(test)]
mod tests;
