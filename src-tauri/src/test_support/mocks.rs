use super::guards::LauncherDirGuard;
use crate::modrinth::client::{clear_response_cache_for_tests, override_api_base_for_tests};

pub struct MockEnv {
    pub dir: LauncherDirGuard,
    pub server: mockito::ServerGuard,
}

impl MockEnv {
    pub async fn acquire(label: &str) -> Self {
        Self {
            dir: LauncherDirGuard::acquire(label).await,
            server: mockito::Server::new_async().await,
        }
    }

    pub async fn acquire_v2(label: &str) -> Self {
        let env = Self::acquire(label).await;
        override_api_base_for_tests(format!("{}/v2", env.server.url()));
        clear_response_cache_for_tests();
        env
    }
}

pub async fn mock_get(
    server: &mut mockito::ServerGuard,
    path: &str,
    status: usize,
    body: &str,
) -> mockito::Mock {
    mock_get_expect(server, path, status, body, 1).await
}

pub async fn mock_get_expect(
    server: &mut mockito::ServerGuard,
    path: &str,
    status: usize,
    body: &str,
    expect: usize,
) -> mockito::Mock {
    server
        .mock("GET", path)
        .with_status(status)
        .with_body(body)
        .expect(expect)
        .create_async()
        .await
}
