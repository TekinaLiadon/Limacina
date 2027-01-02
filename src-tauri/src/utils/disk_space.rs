use std::path::Path;

use sysinfo::Disks;

pub fn available_bytes(path: &Path) -> Option<u64> {
    let target = crate::utils::env_info::strip_verbatim_prefix(
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf()),
    );
    let disks = Disks::new_with_refreshed_list();
    let mounts: Vec<(&Path, u64)> = disks
        .list()
        .iter()
        .map(|disk| (disk.mount_point(), disk.available_space()))
        .collect();
    best_available(&target, &mounts)
}

fn best_available(target: &Path, disks: &[(&Path, u64)]) -> Option<u64> {
    let mut best: Option<(usize, u64)> = None;
    for (mount_point, available) in disks {
        if target.starts_with(mount_point) {
            let mount_len = mount_point.as_os_str().len();
            if best.as_ref().is_none_or(|(len, _)| mount_len >= *len) {
                best = Some((mount_len, *available));
            }
        }
    }
    best.map(|(_, available)| available)
}

pub fn format_bytes(bytes: u64) -> String {
    let gib = bytes as f64 / 1_073_741_824.0;
    if gib >= 1.0 {
        return format!("{gib:.2} ГБ");
    }
    let mib = bytes as f64 / 1_048_576.0;
    format!("{mib:.0} МБ")
}

#[cfg(test)]
mod tests;
