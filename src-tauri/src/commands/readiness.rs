use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::state::config::current_project_config;
use crate::state::dto::{GlobalState, ProjectConfig};
use crate::utils::tauri_err::CommandResult;
use crate::{log_err, log_info};

mod files;
mod java;
mod mods;

use files::check_files;
use java::check_java;
use mods::check_mods;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadinessState {
    Ready,
    NotReady,
    Error,
    NotNeeded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessNode {
    pub state: ReadinessState,
    pub reason: Option<String>,
}

impl ReadinessNode {
    fn ready() -> Self {
        Self {
            state: ReadinessState::Ready,
            reason: None,
        }
    }

    fn not_needed() -> Self {
        Self {
            state: ReadinessState::NotNeeded,
            reason: None,
        }
    }

    fn not_ready(reason: String) -> Self {
        Self {
            state: ReadinessState::NotReady,
            reason: Some(reason),
        }
    }

    fn error(reason: String) -> Self {
        Self {
            state: ReadinessState::Error,
            reason: Some(reason),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchReadiness {
    pub project: String,
    pub java: ReadinessNode,
    pub files: ReadinessNode,
    pub mods: ReadinessNode,
}

#[tauri::command]
pub async fn get_launch_readiness(
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<LaunchReadiness> {
    let project = current_project_config(state.inner()).await?;
    Ok(gather_readiness(&project, state.inner()).await)
}

async fn gather_readiness(project: &ProjectConfig, state: &Mutex<GlobalState>) -> LaunchReadiness {
    let java = check_java(project).await;
    let files = check_files(project).await;
    let mods = check_mods(project, state).await;
    log_readiness(&project.project_name, &java, &files, &mods);
    assemble_readiness(&project.project_name, java, files, mods)
}

fn assemble_readiness(
    project: &str,
    java: ReadinessNode,
    files: ReadinessNode,
    mods: ReadinessNode,
) -> LaunchReadiness {
    LaunchReadiness {
        project: project.to_string(),
        java,
        files,
        mods,
    }
}

fn log_readiness(project: &str, java: &ReadinessNode, files: &ReadinessNode, mods: &ReadinessNode) {
    for node in [java, files, mods] {
        if node.state == ReadinessState::Error {
            log_err!(
                "[readiness] Проект {project}: {}",
                node.reason.as_deref().unwrap_or("ошибка проверки")
            );
        }
    }
    log_info!(
        "[readiness] Проект {project}: Java {:?}, файлы {:?}, моды {:?}",
        java.state,
        files.state,
        mods.state
    );
}

#[cfg(test)]
mod tests;
