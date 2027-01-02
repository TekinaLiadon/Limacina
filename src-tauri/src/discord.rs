use std::env;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock, RwLock as StdRwLock};
use std::time::Duration;

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use tokio::sync::Mutex as AsyncMutex;
use tokio::time::timeout;

use crate::log_err;
use crate::utils::env_info::unix_now_secs;

const IPC_TIMEOUT: Duration = Duration::from_secs(5);

struct GameActivity {
    details: String,
    state: String,
    started_at: i64,
}

struct PresenceActivity {
    details: String,
    state: String,
    started_at: Option<i64>,
}

trait DiscordIpcTransport: Send {
    fn connect(&mut self) -> Result<(), String>;
    fn set_activity(&mut self, activity: PresenceActivity) -> Result<(), String>;
    fn close(&mut self);
}

struct RealClient {
    client: DiscordIpcClient,
}

impl RealClient {
    fn new(client_id: &str) -> Self {
        Self {
            client: DiscordIpcClient::new(client_id),
        }
    }
}

impl DiscordIpcTransport for RealClient {
    fn connect(&mut self) -> Result<(), String> {
        self.client.connect().map_err(|e| e.to_string())
    }

    fn set_activity(&mut self, presence: PresenceActivity) -> Result<(), String> {
        let mut builder = activity::Activity::new()
            .details(presence.details)
            .state(presence.state);
        if let Some(started_at) = presence.started_at {
            builder = builder.timestamps(activity::Timestamps::new().start(started_at));
        }
        self.client.set_activity(builder).map_err(|e| e.to_string())
    }

    fn close(&mut self) {
        let _ = self.client.close();
    }
}

type ClientFactory =
    Arc<dyn Fn(&str) -> Result<Box<dyn DiscordIpcTransport>, String> + Send + Sync>;

static CLIENT_FACTORY: OnceLock<StdRwLock<Option<ClientFactory>>> = OnceLock::new();

fn client_factory() -> Option<ClientFactory> {
    CLIENT_FACTORY
        .get_or_init(|| StdRwLock::new(None))
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn make_client(client_id: &str) -> Result<Box<dyn DiscordIpcTransport>, String> {
    match client_factory() {
        Some(factory) => factory(client_id),
        None => Ok(Box::new(RealClient::new(client_id))),
    }
}

#[cfg(test)]
fn override_client_factory_for_tests(factory: Option<ClientFactory>) {
    *CLIENT_FACTORY
        .get_or_init(|| StdRwLock::new(None))
        .write()
        .unwrap_or_else(|e| e.into_inner()) = factory;
}

#[cfg(test)]
static IPC_TIMEOUT_OVERRIDE: OnceLock<Duration> = OnceLock::new();

fn ipc_timeout() -> Duration {
    #[cfg(test)]
    {
        if let Some(overridden) = IPC_TIMEOUT_OVERRIDE.get() {
            return *overridden;
        }
    }
    IPC_TIMEOUT
}

#[cfg(test)]
fn set_ipc_timeout_for_tests(timeout: Duration) {
    let _ = IPC_TIMEOUT_OVERRIDE.set(timeout);
}

struct DiscordState {
    enabled: bool,
    game: Option<GameActivity>,
    client: Option<Box<dyn DiscordIpcTransport>>,
}

static DISCORD_STATE: OnceLock<StdMutex<DiscordState>> = OnceLock::new();
static APPLY_LOCK: OnceLock<AsyncMutex<()>> = OnceLock::new();

fn discord_state() -> &'static StdMutex<DiscordState> {
    DISCORD_STATE.get_or_init(|| {
        StdMutex::new(DiscordState {
            enabled: true,
            game: None,
            client: None,
        })
    })
}

fn apply_lock() -> &'static AsyncMutex<()> {
    APPLY_LOCK.get_or_init(|| AsyncMutex::new(()))
}

fn client_id() -> Option<String> {
    env::var("DISCORD_CLIENT_ID")
        .ok()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
}

fn presence_of(state: &DiscordState) -> PresenceActivity {
    match &state.game {
        Some(game) => PresenceActivity {
            details: game.details.clone(),
            state: game.state.clone(),
            started_at: Some(game.started_at),
        },
        None => PresenceActivity {
            details: "В лаунчере".to_string(),
            state: env!("CARGO_PKG_NAME").to_string(),
            started_at: None,
        },
    }
}

enum PendingIpc {
    Close(Option<Box<dyn DiscordIpcTransport>>),
    Activity {
        client_id: String,
        presence: PresenceActivity,
        client: Option<Box<dyn DiscordIpcTransport>>,
    },
}

fn take_pending_ipc(state: &mut DiscordState) -> PendingIpc {
    if !state.enabled {
        return PendingIpc::Close(state.client.take());
    }
    match client_id() {
        Some(client_id) => PendingIpc::Activity {
            client_id,
            presence: presence_of(state),
            client: state.client.take(),
        },
        None => PendingIpc::Close(state.client.take()),
    }
}

async fn apply() {
    let _serialization = apply_lock().lock().await;
    let pending = {
        let mut state = discord_state().lock().unwrap_or_else(|e| e.into_inner());
        take_pending_ipc(&mut state)
    };

    match pending {
        PendingIpc::Close(client) => {
            if let Some(mut client) = client {
                let _ = timeout(
                    ipc_timeout(),
                    tokio::task::spawn_blocking(move || client.close()),
                )
                .await;
            }
        }
        PendingIpc::Activity {
            client_id,
            presence,
            client,
        } => {
            let already_connected = client.is_some();
            let task = tokio::task::spawn_blocking(
                move || -> Result<Box<dyn DiscordIpcTransport>, String> {
                    let mut client = match client {
                        Some(client) => client,
                        None => match make_client(&client_id) {
                            Ok(client) => client,
                            Err(e) => {
                                return Err(format!("Не удалось подключиться к Discord: {}", e))
                            }
                        },
                    };
                    if !already_connected {
                        if let Err(e) = client.connect() {
                            return Err(format!("Не удалось подключиться к Discord: {}", e));
                        }
                    }
                    match client.set_activity(presence) {
                        Ok(()) => Ok(client),
                        Err(e) => {
                            client.close();
                            Err(format!("Не удалось обновить Discord-статус: {}", e))
                        }
                    }
                },
            );
            match timeout(ipc_timeout(), task).await {
                Err(_) => log_err!(
                    "Discord IPC не ответил за {:?}, статус не обновлён",
                    ipc_timeout()
                ),
                Ok(joined) => match joined {
                    Err(e) => log_err!("Поток Discord IPC прерван: {}", e),
                    Ok(Err(message)) => log_err!("{}", message),
                    Ok(Ok(client)) => {
                        discord_state()
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .client = Some(client);
                    }
                },
            }
        }
    }
}

async fn update_state(change: impl FnOnce(&mut DiscordState) -> bool) {
    let should_apply = {
        let mut state = discord_state().lock().unwrap_or_else(|e| e.into_inner());
        change(&mut state)
    };
    if !should_apply {
        return;
    }
    apply().await;
}

pub async fn set_enabled(enabled: bool) {
    update_state(|state| {
        state.enabled = enabled;
        true
    })
    .await;
}

pub async fn set_game_activity(
    mc_version: &str,
    project_name: &str,
    exited: Option<Arc<AtomicBool>>,
) {
    update_state(|state| {
        if exited
            .as_ref()
            .is_some_and(|flag| flag.load(AtomicOrdering::Relaxed))
        {
            return false;
        }
        state.game = Some(GameActivity {
            details: format!("Minecraft {}", mc_version),
            state: project_name.to_string(),
            started_at: unix_now_secs() as i64,
        });
        true
    })
    .await;
}

pub async fn on_game_exit() {
    update_state(|state| {
        state.game.take();
        true
    })
    .await;
}

#[cfg(test)]
mod tests;
