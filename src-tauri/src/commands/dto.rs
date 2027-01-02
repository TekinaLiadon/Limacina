use anyhow::Result;

use crate::minecraft::{
    mod_loader::{fabric::Fabric, forge, neoforge},
    structs::ModLoader,
};
use crate::state::dto::ModLoader as ConfigModLoader;
use crate::utils::errors::LauncherError;

pub fn create_mod_loader(loader_type: &ConfigModLoader) -> Result<Box<dyn ModLoader>> {
    match loader_type {
        ConfigModLoader::Vanilla => Err(LauncherError::InvalidInput(
            "Для Vanilla не требуется загрузчик модов, установка и запуск идут без него"
                .to_string(),
        )
        .into()),
        ConfigModLoader::Fabric => Ok(Box::new(Fabric)),
        ConfigModLoader::Forge => Ok(Box::new(forge::LOADER)),
        ConfigModLoader::NeoForge => Ok(Box::new(neoforge::LOADER)),
    }
}

#[cfg(test)]
mod tests;
