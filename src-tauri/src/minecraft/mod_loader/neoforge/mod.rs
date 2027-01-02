pub mod manifest;

use crate::minecraft::mod_loader::{config::VanillaClientJar, manifest::InstallerLoader};

pub(crate) static LOADER: InstallerLoader = InstallerLoader {
    def: &manifest::NEOFORGE,
    client_jar: VanillaClientJar::Drop,
};

#[cfg(test)]
mod tests;
