use super::auth::{build_auth_client, ApiContext};
use super::list::LIST_PAGE_SIZE;
use crate::state::dto::{GlobalState, ModLoader, ProjectConfig, SessionTokens};
use mockito::{Matcher, Mock, Server};
use serde_json::Value;
use tokio::sync::Mutex;

fn state_with_config(
    server_url: &str,
    access_token: &str,
    configure: impl FnOnce(&mut ProjectConfig),
) -> Mutex<GlobalState> {
    let mut project_config = ProjectConfig {
        project_name: "Cordelia".to_string(),
        server_url: Some(server_url.to_string()),
        ..ProjectConfig::default()
    };
    configure(&mut project_config);
    Mutex::new(GlobalState {
        project_config,
        session: Some(SessionTokens {
            access_token: access_token.to_string(),
            uuid: String::new(),
            username: "tester".to_string(),
            project_name: "Cordelia".to_string(),
        }),
        ..GlobalState::default()
    })
}

pub(super) async fn api_context(server: &Server) -> ApiContext {
    ApiContext {
        client: build_auth_client("test-token").expect("клиент"),
        server_url: server.url(),
    }
}

pub(super) fn state_with_server(server_url: &str, access_token: &str) -> Mutex<GlobalState> {
    state_with_config(server_url, access_token, |_| {})
}

pub(super) fn state_with_folders(
    server_url: &str,
    sync_folders: &[&str],
    additive_folders: &[&str],
) -> Mutex<GlobalState> {
    state_with_config(server_url, "test-token", |config| {
        config.sync_folders = sync_folders
            .iter()
            .map(|folder| folder.to_string())
            .collect();
        config.additive_folders = additive_folders
            .iter()
            .map(|folder| folder.to_string())
            .collect();
    })
}

pub(super) fn state_with_optional(
    server_url: &str,
    access_token: &str,
    selection: &[&str],
) -> Mutex<GlobalState> {
    state_with_config(server_url, access_token, |config| {
        config.mod_loader = ModLoader::Fabric;
        config.optional_mods = selection.iter().map(|key| key.to_string()).collect();
    })
}

pub(super) async fn mock_sync_page(
    server: &mut Server,
    offset: usize,
    body: Value,
    total: Option<&str>,
) -> Mock {
    let mut mock = server
        .mock("GET", "/v1/launcher/files/sync")
        .match_query(Matcher::Regex(format!(
            "offset={offset}&limit={LIST_PAGE_SIZE}"
        )))
        .with_status(200)
        .with_body(body.to_string());
    if let Some(total) = total {
        mock = mock.with_header("x-total-count", total);
    }
    mock.create_async().await
}
