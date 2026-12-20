use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

use crate::commands::dto::create_mod_loader;
use crate::commands::game_options::{
    disable_narrator, parse_options_version, OPTIONS_FILE, OPTIONS_VERSION_KEY,
};
use crate::commands::settings_project::extract_java_major;
use crate::discord;
use crate::minecraft::autojoin::{auto_join_args, first_server_address};
use crate::minecraft::process::{spawn_game_process, GameProcess};
use crate::minecraft::structs::{new_launch_config, GameConfig, MinecraftLoader};
use crate::state::dto::{GlobalState, ModLoader, ProjectConfig};
use crate::utils::blocking;
use crate::utils::download_file::write_atomic;
use crate::utils::step_events::StepHandle;
use crate::{
    log_err, log_info, minecraft::vanilla::Vanilla, offline, step_try,
    utils::errors::LauncherError, utils::java::repair_java_path, utils::tauri_err::CommandResult,
};

const GAME_WINDOW_TIMEOUT: Duration = Duration::from_secs(300);

#[tauri::command]
pub async fn start_minecraft(
    app: AppHandle,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    let _guard = crate::state::launch_state::try_acquire_launch_step()?;
    let username = {
        let state = state.lock().await;
        let session = state
            .session
            .as_ref()
            .ok_or_else(|| anyhow!(LauncherError::NoSession))?;
        session.username.clone()
    };
    crate::minecraft::process::ensure_session_free(&username)?;
    start_minecraft_inner(app, state).await
}

struct LaunchContext {
    username: String,
    uuid: String,
    access_token: String,
    project: String,
    mc_version: String,
}

async fn start_minecraft_inner(
    app: AppHandle,
    state: tauri::State<'_, Mutex<GlobalState>>,
) -> CommandResult<()> {
    let config_step = StepHandle::start("launch.config", "Подготовка конфигурации");
    let (ctx, mut project_config) = read_launch_context(&state, config_step.clone()).await?;
    project_config = repair_stale_java_path(state.inner(), project_config).await;

    let authlib = offline::AuthlibLaunch::resolve(&project_config, &ctx.username, &ctx.uuid).await;
    if project_config.online {
        if let Err(e) = crate::commands::cpm_models::sync_player_models(&state).await {
            log_err!("Не удалось синхронизировать модели CPM: {}", e);
        }
    }

    let mut game_config = assemble_game_config(&project_config, &ctx, config_step.clone()).await?;
    apply_auto_join(&project_config, &mut game_config, config_step.clone()).await?;
    probe_java_major_fallback(&state, &mut project_config, &game_config.java_path).await;
    config_step.finish(false);

    if let Err(e) = prepare_options_file(&game_config.game_dir).await {
        log_err!("[start] Не удалось подготовить options.txt: {}", e);
    }

    if crate::state::launch_state::is_launch_cancelled() {
        return Err(LauncherError::Cancelled.into());
    }

    let process_step = StepHandle::start("launch.process", "Запуск процесса игры");
    let spawn_app = app.clone();
    let authlib_server_url = authlib.server_url().map(str::to_owned);
    let spawn_username = ctx.username.clone();
    let spawn_project = ctx.project.clone();
    let process = step_try!(
        process_step,
        blocking(
            "Не удалось запустить процесс игры",
            move || {
                spawn_game_step(
                    spawn_app,
                    game_config,
                    authlib_server_url,
                    project_config.java_version,
                    project_config.cpu_cores,
                    spawn_username,
                    spawn_project,
                )
            }
        )
        .await
        .and_then(|inner| inner)
    );
    if crate::state::launch_state::is_launch_cancelled() {
        crate::minecraft::process::kill_game_process_for(&ctx.username).ok();
        return Err(LauncherError::Cancelled.into());
    }
    process_step.finish(false);

    authlib.stop_on_game_exit(process.exited_flag());

    wait_for_game_window(&process, &ctx.project).await?;
    if crate::state::launch_state::is_launch_cancelled() {
        crate::minecraft::process::kill_game_process_for(&ctx.username).ok();
        return Err(LauncherError::Cancelled.into());
    }
    crate::tray::add_game_session(&app, &ctx.username);
    let _ = app.emit("game-started", ctx.username.clone());
    notify_game_activity(&process, &ctx);
    Ok(())
}

async fn read_launch_context(
    state: &tauri::State<'_, Mutex<GlobalState>>,
    step: StepHandle,
) -> CommandResult<(LaunchContext, ProjectConfig)> {
    let (username, uuid, access_token, project, mc_version, project_config) = {
        let state = state.lock().await;
        let session = step_try!(
            step,
            state
                .session
                .as_ref()
                .ok_or_else(|| anyhow!(LauncherError::NoSession))
        );

        let project = state.project_config.project_name.clone();
        step_try!(
            step,
            if session.project_name != project {
                Err(anyhow!(LauncherError::SessionMismatch(
                    session.project_name.clone(),
                    project.clone()
                )))
            } else {
                Ok(())
            }
        );
        let mc_version = state.project_config.mc_version.clone();
        let mod_loader = state.project_config.mod_loader.clone();

        log_info!(
            "[start] Запуск для проекта={}, версия={}, лоадер={:?}, пользователь={}, онлайн={}",
            project,
            mc_version,
            mod_loader,
            session.username,
            state.project_config.online
        );

        (
            session.username.clone(),
            session.uuid.clone(),
            session.access_token.clone(),
            project,
            mc_version,
            state.project_config.clone(),
        )
    };

    Ok((
        LaunchContext {
            username,
            uuid,
            access_token,
            project,
            mc_version,
        },
        project_config,
    ))
}

async fn probe_java_major_fallback(
    state: &tauri::State<'_, Mutex<GlobalState>>,
    project_config: &mut ProjectConfig,
    java_path: &Path,
) {
    if project_config.java_version.is_some() {
        return;
    }
    let Some(major) = probe_installed_java_major(java_path).await else {
        log_info!(
            "[start] Не удалось определить версию установленной Java, CDS-ускорение не включается"
        );
        return;
    };
    if let Err(e) =
        crate::state::config::update_project_config(state, async |stored: &mut ProjectConfig| {
            if stored.java_version.is_none() {
                stored.java_version = Some(major);
            }
            Ok(())
        })
        .await
    {
        log_err!(
            "[start] Не удалось сохранить определённую версию Java: {}",
            e
        );
    }
    project_config.java_version = Some(major);
}

async fn probe_installed_java_major(java_path: &Path) -> Option<u32> {
    let output = tokio::process::Command::new(java_path)
        .arg("-version")
        .output()
        .await
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    extract_java_major(&text)
}

fn spawn_game_step(
    app: AppHandle,
    game_config: GameConfig,
    authlib_server_url: Option<String>,
    java_major: Option<u32>,
    cpu_cores: Option<u16>,
    username: String,
    project: String,
) -> anyhow::Result<GameProcess> {
    LauncherError::classify(
        spawn_game_process(
            app,
            game_config,
            authlib_server_url.as_deref(),
            username,
            project.clone(),
            java_major,
            cpu_cores,
        )
        .with_context(|| format!("Не удалось запустить Minecraft (проект: {project})")),
        LauncherError::GameProcess,
    )
}

async fn assemble_game_config(
    project_config: &ProjectConfig,
    ctx: &LaunchContext,
    step: StepHandle,
) -> CommandResult<GameConfig> {
    let config = step_try!(
        step,
        LauncherError::classify(
            new_launch_config(&ctx.username, &ctx.uuid, &ctx.access_token, project_config)
                .with_context(|| format!(
                    "Не удалось создать конфиг запуска (проект: {})",
                    ctx.project
                )),
            LauncherError::ManifestParse
        )
    );
    let vanilla_config = step_try!(
        step,
        LauncherError::classify(
            Vanilla
                .config(project_config, &config)
                .await
                .with_context(|| format!(
                    "Не удалось получить конфиг Vanilla (проект: {})",
                    ctx.project
                )),
            LauncherError::ManifestParse
        )
    );

    if matches!(project_config.mod_loader, ModLoader::Vanilla) {
        return Ok(vanilla_config);
    }
    let loader = step_try!(step, create_mod_loader(&project_config.mod_loader));
    let versions = step_try!(
        step,
        LauncherError::classify(
            loader
                .versions(project_config)
                .await
                .with_context(|| format!(
                    "Не удалось получить список версий загрузчика модов (проект: {})",
                    ctx.project
                )),
            LauncherError::ManifestParse
        )
    );
    let version = step_try!(
        step,
        LauncherError::classify(
            loader
                .version_current(project_config, &versions)
                .await
                .with_context(|| format!(
                    "Не удалось получить текущую версию загрузчика модов (проект: {})",
                    ctx.project
                )),
            LauncherError::ManifestParse
        )
    );
    Ok(step_try!(
        step,
        LauncherError::classify(
            loader
                .config(project_config, vanilla_config, &version)
                .await
                .with_context(|| format!(
                    "Не удалось собрать конфиг игры (проект: {})",
                    ctx.project
                )),
            LauncherError::LoaderSetup
        )
    ))
}

async fn apply_auto_join(
    project_config: &ProjectConfig,
    game_config: &mut GameConfig,
    step: StepHandle,
) -> CommandResult<()> {
    if !project_config.auto_join_server {
        return Ok(());
    }
    let game_dir = game_config.game_dir.clone();
    let address = step_try!(
        step,
        LauncherError::classify(
            blocking(
                "Не удалось прочитать servers.dat",
                move || { first_server_address(&game_dir) }
            )
            .await
            .and_then(|inner| inner)
            .with_context(|| format!(
                "Не удалось прочитать servers.dat (проект: {})",
                project_config.project_name
            )),
            LauncherError::DiskIo
        )
        .and_then(|address| {
            address.ok_or_else(|| {
                anyhow!(LauncherError::InvalidInput(format!(
                    "Автозаход включён, но в servers.dat нет серверов (проект: {})",
                    project_config.project_name
                )))
            })
        })
    );
    let join_args = auto_join_args(&address, &project_config.mc_version);
    if !join_args.is_empty() {
        log_info!("[start] Автозаход на сервер: {}", address);
        game_config.game_args.extend(join_args);
    }
    Ok(())
}

async fn wait_for_game_window(process: &GameProcess, project: &str) -> CommandResult<()> {
    let window_step = StepHandle::start("launch.window", "Ожидание окна игры");
    step_try!(
        window_step.clone(),
        LauncherError::classify(
            process
                .wait_for_window(GAME_WINDOW_TIMEOUT)
                .await
                .with_context(|| format!("Проект: {}", project)),
            LauncherError::GameProcess
        )
    );
    if !process.window_opened() {
        window_step.detail(&format!(
            "Окно игры не обнаружено за {} сек, оно может открыться позже",
            GAME_WINDOW_TIMEOUT.as_secs()
        ));
    }
    window_step.finish(false);
    Ok(())
}

fn notify_game_activity(process: &GameProcess, ctx: &LaunchContext) {
    if process.has_exited() {
        return;
    }
    let exited = process.exited_flag();
    let mc_version = ctx.mc_version.clone();
    let project = ctx.project.clone();
    tauri::async_runtime::spawn(async move {
        discord::set_game_activity(&mc_version, &project, Some(exited)).await;
    });
}

enum ExitBehavior {
    MinimizeToTray,
    Terminate,
}

fn exit_behavior(minimize_to_tray: bool) -> ExitBehavior {
    if minimize_to_tray {
        ExitBehavior::MinimizeToTray
    } else {
        ExitBehavior::Terminate
    }
}

#[tauri::command]
pub async fn exit_launcher(app: AppHandle) -> CommandResult<()> {
    match exit_behavior(crate::tray::minimize_to_tray_enabled()) {
        ExitBehavior::MinimizeToTray => {
            log_info!("Закрытие лаунчера после запуска игры: сворачивание в трей");
            match app.get_webview_window("main") {
                Some(window) => {
                    if let Err(e) = window.close() {
                        log_err!("Не удалось спрятать окно лаунчера в трей: {}", e);
                    }
                }
                None => app.exit(0),
            }
        }
        ExitBehavior::Terminate => {
            log_info!("Закрытие лаунчера после запуска игры");
            app.exit(0);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn get_game_state() -> CommandResult<Vec<String>> {
    Ok(crate::minecraft::process::game_usernames())
}

#[tauri::command]
pub async fn get_launch_state() -> CommandResult<bool> {
    Ok(crate::state::launch_state::launch_in_progress())
}

#[tauri::command]
pub async fn cancel_launch() -> CommandResult<bool> {
    Ok(crate::state::launch_state::request_launch_cancel())
}

#[tauri::command]
pub async fn kill_game_process() -> CommandResult<()> {
    blocking(
        "Не удалось завершить процесс игры",
        crate::minecraft::process::kill_game_process,
    )
    .await??;
    Ok(())
}

async fn repair_stale_java_path(
    state: &Mutex<GlobalState>,
    mut config: ProjectConfig,
) -> ProjectConfig {
    let Some(stored) = config.java_path.clone() else {
        return config;
    };
    let stored_path = PathBuf::from(&stored);
    if tokio::fs::try_exists(&stored_path).await.unwrap_or(false) {
        return config;
    }
    let Some(repaired) = repair_java_path(&stored_path) else {
        return config;
    };
    log_info!(
        "[start] Сохранённый путь Java {:?} не найден, одноразово заменён на {:?}",
        stored_path,
        repaired
    );
    let repaired_path = repaired.to_string_lossy().into_owned();
    let broken_path = stored;
    if let Err(e) =
        crate::state::config::update_project_config(state, async |stored: &mut ProjectConfig| {
            if stored.java_path.as_deref() == Some(broken_path.as_str()) {
                stored.java_path = Some(repaired_path);
            }
            Ok(())
        })
        .await
    {
        log_err!("[start] Не удалось сохранить исправленный путь Java: {}", e);
    }
    config.java_path = Some(repaired.to_string_lossy().into_owned());
    config
}

async fn prepare_options_file(game_dir: &Path) -> anyhow::Result<()> {
    let path = game_dir.join(OPTIONS_FILE);
    let existing = match tokio::fs::read_to_string(&path).await {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => bail!("Не удалось прочитать {:?}: {}", path, e),
    };
    if parse_options_version(&existing).is_none() {
        log_err!(
            "[start] В {:?} нет ключа {}: игра заменит файл дефолтными настройками",
            path,
            OPTIONS_VERSION_KEY
        );
        return Ok(());
    }

    let patched = disable_narrator(&existing);
    if patched == existing {
        return Ok(());
    }
    write_atomic(&path, patched.as_bytes())
        .await
        .with_context(|| format!("Не удалось записать {:?}", path))?;
    Ok(())
}

#[cfg(test)]
mod repair_java_path_tests {
    use super::repair_stale_java_path;
    use crate::state::config::load_config;
    use crate::state::dto::{GlobalState, ProjectConfig};
    use crate::test_support::LauncherDirGuard;
    use crate::utils::java::write_fake_java_binary;
    use tokio::sync::Mutex;

    fn config_with_java(java_path: Option<&str>) -> ProjectConfig {
        ProjectConfig {
            project_name: "Cordelia".to_string(),
            java_path: java_path.map(str::to_string),
            ..ProjectConfig::default()
        }
    }

    async fn seeded_state(java_path: &str) -> Mutex<GlobalState> {
        let base = config_with_java(Some(java_path));
        base.save_config()
            .await
            .expect("сохранение базового конфига");
        Mutex::new(GlobalState {
            project_config: base,
            ..GlobalState::default()
        })
    }

    #[tokio::test]
    async fn keeps_untouched_config_when_java_path_exists() {
        let guard = LauncherDirGuard::acquire("repair_java_kept").await;
        let java = write_fake_java_binary(&guard.project_dir("Cordelia"), "runtime/bin/java");
        let state = seeded_state(java.to_string_lossy().as_ref()).await;

        let result = repair_stale_java_path(
            &state,
            config_with_java(Some(java.to_string_lossy().as_ref())),
        )
        .await;

        assert_eq!(
            result.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref()),
            "существующий путь не должен трогаться"
        );
        let stored = load_config("Cordelia").await.expect("конфиг читается");
        assert_eq!(
            stored.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref())
        );
    }

    #[tokio::test]
    async fn replaces_stale_launcher_root_path_once() {
        let guard = LauncherDirGuard::acquire("repair_java_stale").await;
        let java = write_fake_java_binary(guard.root(), "java/21/bin/java");
        let stale = "/old-launcher-root/java/21/bin/java";
        let state = seeded_state(stale).await;

        let result = repair_stale_java_path(&state, config_with_java(Some(stale))).await;

        assert_eq!(
            result.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref()),
            "путь должен переезжать на актуальный корень лаунчера"
        );
        let stored = load_config("Cordelia").await.expect("конфиг читается");
        assert_eq!(
            stored.java_path.as_deref(),
            Some(java.to_string_lossy().as_ref()),
            "исправленный путь должен персиститься"
        );
    }

    #[tokio::test]
    async fn keeps_config_when_repair_has_no_candidate() {
        let _guard = LauncherDirGuard::acquire("repair_java_none").await;
        let state = seeded_state("placeholder").await;

        let result = repair_stale_java_path(&state, config_with_java(Some("/usr/bin/java"))).await;

        assert_eq!(
            result.java_path.as_deref(),
            Some("/usr/bin/java"),
            "путь без java-хвоста внутри лаунчера не чинится"
        );
    }

    #[tokio::test]
    async fn keeps_config_without_saved_java_path() {
        let _guard = LauncherDirGuard::acquire("repair_java_absent").await;
        let state = seeded_state("").await;

        let result = repair_stale_java_path(&state, config_with_java(None)).await;

        assert!(result.java_path.is_none());
    }
}

#[cfg(test)]
mod exit_launcher_tests {
    use super::{exit_behavior, ExitBehavior};

    #[test]
    fn exit_behavior_follows_minimize_to_tray_setting() {
        assert!(matches!(exit_behavior(true), ExitBehavior::MinimizeToTray));
        assert!(matches!(exit_behavior(false), ExitBehavior::Terminate));
    }
}

#[cfg(test)]
mod options_file_tests {
    use super::prepare_options_file;
    use crate::commands::game_options::OPTIONS_FILE;
    use crate::test_support::TempDir;
    use std::fs;

    fn write_options(dir: &TempDir, content: &str) {
        fs::write(dir.0.join(OPTIONS_FILE), content).expect("запись options.txt");
    }

    fn read_options(dir: &TempDir) -> String {
        fs::read_to_string(dir.0.join(OPTIONS_FILE)).expect("чтение options.txt")
    }

    #[tokio::test]
    async fn prepare_options_file_disables_narrator_and_welcome_screen() {
        let dir = TempDir::new("options_narrator_replace");
        write_options(&dir, "version:2586\nmusicVolume:0.5\nnarrator:2\nfov:70\n");

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert_eq!(
            read_options(&dir),
            "version:2586\nmusicVolume:0.5\nnarrator:0\nfov:70\nonboardAccessibility:false\n"
        );
    }

    #[tokio::test]
    async fn prepare_options_file_leaves_prepared_file_unchanged() {
        let dir = TempDir::new("options_narrator_already_off");
        let content = "version:2586\nnarrator:0\nonboardAccessibility:false\n";
        write_options(&dir, content);

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert_eq!(read_options(&dir), content);
    }

    #[tokio::test]
    async fn prepare_options_file_does_not_create_missing_file() {
        let dir = TempDir::new("options_missing");

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert!(
            !dir.0.join(OPTIONS_FILE).exists(),
            "файл options.txt создаёт сама игра"
        );
    }

    #[tokio::test]
    async fn prepare_options_file_keeps_file_without_version_untouched() {
        let dir = TempDir::new("options_without_version");
        write_options(&dir, "fov:0.5\nnarrator:2\n");

        prepare_options_file(&dir.0)
            .await
            .expect("подготовка options.txt");

        assert_eq!(
            read_options(&dir),
            "fov:0.5\nnarrator:2\n",
            "файл без ключа version игра заменяет дефолтным, патчить его нечего"
        );
    }
}

#[cfg(test)]
mod auto_join_tests {
    use super::apply_auto_join;
    use crate::minecraft::structs::test_helpers::test_game_config;
    use crate::state::dto::ProjectConfig;
    use crate::test_support::{write_servers_dat, ServersDatContainer, TempDir};
    use crate::utils::step_events::StepHandle;

    fn project_config(mc_version: &str, auto_join: bool) -> ProjectConfig {
        ProjectConfig {
            auto_join_server: auto_join,
            mc_version: mc_version.to_string(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn appends_quick_play_args_for_modern_version() {
        let dir = TempDir::new("autojoin_quickplay");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);
        let mut game = test_game_config(&dir.0);

        apply_auto_join(
            &project_config("1.20.4", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect("автозаход должен примениться");

        assert!(game
            .game_args
            .contains(&"--quickPlayMultiplayer".to_string()));
        assert!(
            game.game_args
                .windows(2)
                .any(|pair| pair[0] == "--quickPlayMultiplayer"
                    && pair[1] == "play.example.com:25565")
        );
    }

    #[tokio::test]
    async fn appends_legacy_server_args_for_old_version() {
        let dir = TempDir::new("autojoin_legacy");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);
        let mut game = test_game_config(&dir.0);

        apply_auto_join(
            &project_config("1.16.5", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect("автозаход должен примениться");

        assert!(game
            .game_args
            .windows(2)
            .any(|pair| pair[0] == "--server" && pair[1] == "play.example.com"));
        assert!(game
            .game_args
            .windows(2)
            .any(|pair| pair[0] == "--port" && pair[1] == "25565"));
    }

    #[tokio::test]
    async fn disabled_flag_leaves_args_untouched() {
        let dir = TempDir::new("autojoin_disabled");
        write_servers_dat(&dir.0, "play.example.com:25565", ServersDatContainer::Raw);
        let mut game = test_game_config(&dir.0);

        apply_auto_join(
            &project_config("1.20.4", false),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect("выключенный автозаход не должен давать ошибку");

        assert!(game.game_args.is_empty(), "аргументы не должны добавляться");
    }

    #[tokio::test]
    async fn missing_servers_dat_is_input_error() {
        let dir = TempDir::new("autojoin_missing");
        let mut game = test_game_config(&dir.0);

        let error = apply_auto_join(
            &project_config("1.20.4", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect_err("запуск без servers.dat должен дать ошибку");

        assert!(
            error.message.contains("в servers.dat нет серверов"),
            "ошибка должна называть причину: {}",
            error.message
        );
    }

    #[tokio::test]
    async fn garbage_servers_dat_keeps_manifest_parse_error() {
        let dir = TempDir::new("autojoin_garbage");
        std::fs::write(dir.0.join("servers.dat"), b"PK\x03\x04fake zip").expect("запись мусора");
        let mut game = test_game_config(&dir.0);

        let error = apply_auto_join(
            &project_config("1.20.4", true),
            &mut game,
            StepHandle::start("test.autojoin", "Тест автозахода"),
        )
        .await
        .expect_err("битый servers.dat должен дать ошибку");

        assert_eq!(error.code, "manifest_parse");
        assert!(
            error.message.contains("Не удалось обработать манифест"),
            "типизированная ошибка должна сохраниться: {}",
            error.message
        );
    }
}

#[cfg(test)]
mod java_major_probe_tests {
    use super::probe_installed_java_major;
    use crate::test_support::TempDir;

    #[cfg(unix)]
    fn write_script(dir: &TempDir, name: &str, body: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.0.join(name);
        std::fs::write(&path, body).expect("запись скрипта-заглушки");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("права на исполнение");
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_reads_major_from_java_version_banner() {
        let dir = TempDir::new("start_probe_java");
        let java = write_script(
            &dir,
            "java",
            "#!/bin/sh\necho 'openjdk version \"21.0.1\" 2023-10-17' >&2\n",
        );
        let legacy = write_script(
            &dir,
            "java8",
            "#!/bin/sh\necho 'openjdk version \"1.8.0_392\"' >&2\n",
        );

        assert_eq!(probe_installed_java_major(&java).await, Some(21));
        assert_eq!(probe_installed_java_major(&legacy).await, Some(8));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_returns_none_for_unparsable_or_missing_java() {
        let dir = TempDir::new("start_probe_java_bad");
        let garbage = write_script(&dir, "not-java", "#!/bin/sh\necho 'не java' >&2\n");

        assert_eq!(probe_installed_java_major(&garbage).await, None);
        assert_eq!(
            probe_installed_java_major(&dir.0.join("missing")).await,
            None,
            "не запускающаяся Java не даёт версию"
        );
    }
}
