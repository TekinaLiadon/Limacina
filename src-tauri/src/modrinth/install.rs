mod apply;
mod cleanup;
mod manifest;
mod resolve;

pub use apply::{install_project, InstallContext};
#[allow(unused_imports)]
pub use apply::{InstallReport, ModCleanupReport};
#[allow(unused_imports)]
pub use cleanup::UpdateCheck;
pub use cleanup::{check_updates, cleanup_mods_outside_set, uninstall_project};
#[cfg(test)]
#[allow(unused_imports)]
pub use manifest::sync_installed_from_hashes;
#[allow(unused_imports)]
pub use manifest::{load_manifest, save_manifest};
pub use manifest::{sync_installed_from_scan, sync_installed_from_scan_full};
#[allow(unused_imports)]
pub use resolve::pick_version;

#[cfg(test)]
mod test_support;
