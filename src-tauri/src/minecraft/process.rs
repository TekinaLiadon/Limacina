mod jvm_args;
mod launch;
mod output;
mod session;

pub(crate) use jvm_args::validate_jvm_args;
#[cfg(target_os = "windows")]
pub(crate) use launch::CREATE_NO_WINDOW;
pub use launch::{find_authlib_jar, spawn_game_process, GameExitPayload, GameProcess};
pub use session::{
    ensure_session_free, game_running, game_usernames, kill_game_process, kill_game_process_for,
    project_game_username,
};
#[cfg(test)]
pub(crate) use session::{lock_game_registry_tests, TestGameSessionGuard};
