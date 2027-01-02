#[cfg(target_os = "linux")]
use std::path::PathBuf;

use tauri::AppHandle;

use crate::utils::env_info::exe_dir;
use crate::utils::tauri_err::CommandResult;

#[tauri::command]
pub async fn get_notification_icon(app: AppHandle) -> CommandResult<Option<String>> {
    Ok(resolve_notification_icon(&app))
}

#[cfg(target_os = "linux")]
fn resolve_notification_icon(app: &AppHandle) -> Option<String> {
    let names = icon_names(app);
    let candidates = notification_icon_candidates(&names, dev_icons_dir(), exe_dir());
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

#[cfg(not(target_os = "linux"))]
fn resolve_notification_icon(_app: &AppHandle) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
fn icon_names(app: &AppHandle) -> Vec<String> {
    let mut names = vec![app.config().identifier.clone()];
    if let Some(product_name) = app.config().product_name.clone() {
        names.push(product_name);
    }
    names
}

#[cfg(target_os = "linux")]
fn dev_icons_dir() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("icons");
    dir.is_dir().then_some(dir)
}

#[cfg(target_os = "linux")]
const ICON_SIZES: [&str; 6] = ["512x512", "256x256", "128x128", "64x64", "48x48", "32x32"];

#[cfg(target_os = "linux")]
fn notification_icon_candidates(
    names: &[String],
    dev_icons: Option<PathBuf>,
    exe_dir: Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(dir) = dev_icons {
        candidates.push(dir.join("32x32.png"));
        candidates.push(dir.join("128x128.png"));
    }

    if let Some(dir) = exe_dir {
        candidates.push(dir.join("icons").join("32x32.png"));
        let share = dir.join("../share/icons/hicolor");
        for name in names {
            for size in ICON_SIZES {
                candidates.push(share.join(format!("{size}/apps/{name}.png")));
            }
            candidates.push(dir.join(format!("../share/pixmaps/{name}.png")));
        }
    }

    for name in names {
        for size in ICON_SIZES {
            candidates.push(PathBuf::from(format!(
                "/usr/share/icons/hicolor/{size}/apps/{name}.png"
            )));
            candidates.push(PathBuf::from(format!("/usr/share/pixmaps/{name}.png")));
        }
    }

    candidates
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
