use anyhow::{Context, Result};
use std::path::Path;

use crate::utils::errors::LauncherError;

pub struct AllowlistedRead {
    extension: &'static str,
    max_bytes: u64,
    unit_bytes: u64,
    unit_label: &'static str,
    what: &'static str,
}

impl AllowlistedRead {
    pub const fn new(
        extension: &'static str,
        max_bytes: u64,
        unit_bytes: u64,
        unit_label: &'static str,
        what: &'static str,
    ) -> Self {
        Self {
            extension,
            max_bytes,
            unit_bytes,
            unit_label,
            what,
        }
    }

    pub fn matches_extension(&self, path: &str) -> bool {
        has_extension(path, self.extension)
    }

    pub async fn read(&self, path: &str) -> Result<Vec<u8>> {
        if !self.matches_extension(path) {
            return Err(LauncherError::InvalidInput(format!(
                "Открывать можно только файлы с расширением .{}",
                self.extension
            ))
            .into());
        }
        let metadata = LauncherError::classify(
            tokio::fs::metadata(path)
                .await
                .with_context(|| self.read_error(path)),
            LauncherError::DiskIo,
        )?;
        if !metadata.is_file() {
            return Err(LauncherError::InvalidInput(format!(
                "Выбранный путь не является файлом: {:?}",
                path
            ))
            .into());
        }
        self.ensure_size(metadata.len())?;
        let bytes = tokio::fs::read(path)
            .await
            .with_context(|| self.read_error(path))?;
        self.ensure_size(bytes.len() as u64)?;
        Ok(bytes)
    }

    pub async fn read_selected(&self, path: &str) -> Result<Vec<u8>> {
        let canonical = crate::utils::path_access::resolve_selected_file(path)?;
        let canonical = canonical.to_string_lossy().into_owned();
        self.read(&canonical).await
    }

    pub(crate) fn ensure_size(&self, len: u64) -> Result<()> {
        if len <= self.max_bytes {
            return Ok(());
        }
        Err(LauncherError::InvalidInput(format!(
            "Файл {} слишком большой: {} {}, максимум {} {}",
            self.what,
            len / self.unit_bytes,
            self.unit_label,
            self.max_bytes / self.unit_bytes,
            self.unit_label
        ))
        .into())
    }

    fn read_error(&self, path: &str) -> String {
        format!("Не удалось прочитать файл {} {:?}", self.what, path)
    }
}

pub fn has_extension(path: &str, extension: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

#[cfg(test)]
mod tests;
