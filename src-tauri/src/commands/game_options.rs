use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::log_err;
use crate::log_info;
use crate::utils::blocking;
use crate::utils::download_file::read_to_string_opt;
use crate::utils::tauri_err::CommandResult;

mod files;
mod format;

pub use files::{clear_pending_after_install, install_options_for_project};
pub use format::{
    apply_options_version, client_data_version, disable_narrator, merge_options, parse_options,
    parse_options_version,
};

use files::write_options_file;
use format::uses_normalized_fov;

pub const SETTINGS_DIR_NAME: &str = "settings";
pub const GLOBAL_OPTIONS_FILE: &str = "game_options.json";
pub const PENDING_OPTIONS_FILE: &str = "pending_game_options.json";
pub const OPTIONS_FILE: &str = "options.txt";

pub const OPTIONS_VERSION_KEY: &str = "version";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GameOptions {
    pub fov: f64,
    pub gamma: f64,
    pub render_distance: u32,
    pub simulation_distance: u32,
    pub max_fps: u32,
    pub enable_vsync: bool,
    pub graphics_mode: u32,
    pub mipmap_levels: u32,
    pub particles: u32,
    pub entity_shadows: bool,
    pub ao: bool,
    pub render_clouds: String,
    pub fullscreen: bool,
    pub gui_scale: u32,
    pub sound_master: f64,
    pub sound_music: f64,
    pub sound_record: f64,
    pub sound_weather: f64,
    pub sound_block: f64,
    pub sound_hostile: f64,
    pub sound_neutral: f64,
    pub sound_player: f64,
    pub sound_ambient: f64,
    pub sound_voice: f64,
    pub chat_scale: f64,
    pub chat_width: f64,
    pub chat_opacity: f64,
    pub chat_line_spacing: f64,
    pub chat_delay: f64,
    pub text_background_opacity: f64,
    pub chat_visibility: String,
    pub chat_colors: bool,
    pub chat_links: bool,
    pub chat_links_prompt: bool,
    pub resource_packs: Vec<String>,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self {
            fov: 70.0,
            gamma: 0.5,
            render_distance: 12,
            simulation_distance: 12,
            max_fps: 120,
            enable_vsync: true,
            graphics_mode: 1,
            mipmap_levels: 4,
            particles: 0,
            entity_shadows: true,
            ao: true,
            render_clouds: "true".to_string(),
            fullscreen: false,
            gui_scale: 0,
            sound_master: 1.0,
            sound_music: 1.0,
            sound_record: 1.0,
            sound_weather: 1.0,
            sound_block: 1.0,
            sound_hostile: 1.0,
            sound_neutral: 1.0,
            sound_player: 1.0,
            sound_ambient: 1.0,
            sound_voice: 1.0,
            chat_scale: 1.0,
            chat_width: 1.0,
            chat_opacity: 1.0,
            chat_line_spacing: 0.0,
            chat_delay: 0.0,
            text_background_opacity: 0.5,
            chat_visibility: "full".to_string(),
            chat_colors: true,
            chat_links: true,
            chat_links_prompt: true,
            resource_packs: Vec::new(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameOptionsData {
    pub options: GameOptions,
    pub version_ready: bool,
    pub available_resource_packs: Vec<String>,
    pub has_global: bool,
}

pub async fn install_game_options(
    game_dir: &Path,
    mc_version: &str,
    options: Option<&GameOptions>,
) -> Result<()> {
    let path = game_dir.join(OPTIONS_FILE);
    let existing = read_to_string_opt(&path).await?;
    let jar_dir = game_dir.to_path_buf();
    let jar_version = mc_version.to_string();
    let data_version = blocking(
        "Не удалось прочитать data version из client jar",
        move || client_data_version(&jar_dir, &jar_version),
    )
    .await
    .ok()
    .flatten();
    let Some(data_version) = data_version else {
        log_err!(
            "[game-options] Не удалось прочитать data version из {mc_version}.jar: {OPTIONS_FILE} не создаём"
        );
        return Ok(());
    };

    let mut content = match existing.as_deref() {
        Some(content) => apply_options_version(content, data_version),
        None => format!("{OPTIONS_VERSION_KEY}:{data_version}\n"),
    };
    if let Some(options) = options {
        content = merge_options(Some(&content), options, uses_normalized_fov(mc_version));
    }
    content = disable_narrator(&content);
    write_options_file(&path, &content).await?;

    log_info!(
        "[game-options] {} проекта выровнен по клиенту {} (data version {})",
        OPTIONS_FILE,
        mc_version,
        data_version
    );
    Ok(())
}

#[tauri::command]
pub async fn get_game_options(project_name: String) -> CommandResult<GameOptionsData> {
    Ok(files::get_game_options_inner(&project_name).await?)
}

#[tauri::command]
pub async fn save_game_options(project_name: String, options: GameOptions) -> CommandResult<()> {
    files::save_game_options_inner(&project_name, &options).await?;
    Ok(())
}

#[tauri::command]
pub async fn save_global_game_options(options: GameOptions) -> CommandResult<()> {
    files::save_global_game_options_inner(&options).await?;
    Ok(())
}

#[tauri::command]
pub async fn import_global_game_options() -> CommandResult<Option<GameOptions>> {
    Ok(files::import_global_game_options_inner().await?)
}
