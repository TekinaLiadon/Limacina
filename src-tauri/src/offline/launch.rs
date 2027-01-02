use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::log_err;
use crate::state::dto::ProjectConfig;

use super::server::SkinServer;
use super::start_offline_skin_server;

pub struct AuthlibLaunch {
    server_url: Option<String>,
    skin_server: Option<SkinServer>,
}

impl AuthlibLaunch {
    pub async fn resolve(project_config: &ProjectConfig, username: &str, uuid: &str) -> Self {
        if project_config.online {
            return Self {
                server_url: project_config.resolved_server_url(),
                skin_server: None,
            };
        }
        let skin_server =
            match start_offline_skin_server(&project_config.project_name, username, uuid).await {
                Ok(server) => server,
                Err(e) => {
                    log_err!(
                        "[start] Офлайн-скин недоступен, запуск без скина ({}): {}",
                        project_config.project_name,
                        e
                    );
                    None
                }
            };
        let server_url = skin_server.as_ref().map(|server| server.url().to_string());
        Self {
            server_url,
            skin_server,
        }
    }

    pub fn server_url(&self) -> Option<&str> {
        self.server_url.as_deref()
    }

    pub fn stop_on_game_exit(mut self, exited: Arc<AtomicBool>) {
        let Some(server) = self.skin_server.take() else {
            return;
        };
        tauri::async_runtime::spawn_blocking(move || {
            loop {
                if exited.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            server.stop();
        });
    }
}

impl Drop for AuthlibLaunch {
    fn drop(&mut self) {
        if let Some(server) = self.skin_server.take() {
            server.stop();
        }
    }
}

#[cfg(test)]
mod tests;
