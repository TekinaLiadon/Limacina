import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import type { Color } from '@tauri-apps/api/webview'
import { reportError } from '../utils/reportError'
import type { AppInitData, UpdateInfo, LauncherConfig, ProjectConfig, OptionalModEntry, ModLoaderKind, ConsoleLog, StepEvent, UserContentItem, SessionInfo, JavaDistribution, JavaProbe, GameExitInfo, IntegrityReport, LaunchReadiness, ServerStatus, GameOptions, GameOptionsData, SkinModelMode, LauncherSettingsPayload, SavePlayerModelPayload, FiguraAvatarEntry, FiguraAvatarData, ModrinthSearchResult, ModrinthProjectDetails, ModrinthInstalledMod, ModrinthUpdateCheck, ModrinthInstallResult, ModrinthExportMod, ModrinthExportReport, ModrinthImportPreview, ModrinthImportReport } from '../types'

export interface CommandErrorPayload {
  code: string
  message: string
}

const INTERNAL_ERROR_CODE = 'internal'

export const AUTH_NO_SAVED_CREDENTIALS_CODE = 'auth_no_saved_credentials'

function isCommandErrorPayload(value: unknown): value is CommandErrorPayload {
  if (typeof value !== 'object' || value === null) return false
  if (!('code' in value) || !('message' in value)) return false
  return typeof value.code === 'string' && typeof value.message === 'string'
}

export function getCommandError(e: unknown): CommandErrorPayload {
  if (isCommandErrorPayload(e)) return { code: e.code, message: e.message }
  if (typeof e === 'string') return { code: INTERNAL_ERROR_CODE, message: e }
  if (e instanceof Error) return { code: INTERNAL_ERROR_CODE, message: e.message }
  return { code: INTERNAL_ERROR_CODE, message: String(e) }
}

export function getErrorMessage(e: unknown): string {
  return getCommandError(e).message
}

export async function getAppInitData(): Promise<AppInitData> {
  return invoke<AppInitData>('get_app_init_data')
}

export type { UnlistenFn } from '@tauri-apps/api/event'

export async function checkUpdate(): Promise<UpdateInfo | null> {
  return invoke<UpdateInfo | null>('check_update')
}

export async function getLauncherVersions(): Promise<UpdateInfo[]> {
  return invoke<UpdateInfo[]>('get_launcher_versions')
}

export async function applyUpdateCmd(version: string | null = null): Promise<void> {
  return invoke('apply_update_cmd', { version })
}

export async function getServerStatus(): Promise<ServerStatus> {
  return invoke<ServerStatus>('get_server_status')
}

export async function getLaunchReadiness(): Promise<LaunchReadiness> {
  return invoke<LaunchReadiness>('get_launch_readiness')
}

export async function loadSettingsProject(projectName: string): Promise<ProjectConfig> {
  return invoke<ProjectConfig>('load_settings_project', { projectName })
}

export async function saveSettingsProject(config: ProjectConfig): Promise<ProjectConfig> {
  return invoke<ProjectConfig>('save_settings_project', { config })
}

export async function probeJava(path: string): Promise<JavaProbe> {
  return invoke<JavaProbe>('probe_java_version', { path })
}

export async function selectJavaFolder(): Promise<string | null> {
  return invoke<string | null>('select_java_folder')
}

export async function availableCpuCores(): Promise<number> {
  return invoke<number>('available_cpu_cores')
}

export async function saveLauncherConfig(parentPath: string): Promise<LauncherConfig> {
  return invoke<LauncherConfig>('save_launcher_config', { parentPath })
}

export async function saveLauncherSettings(settings: LauncherSettingsPayload): Promise<LauncherConfig> {
  return invoke<LauncherConfig>('save_launcher_settings', { settings })
}

export async function clearMinecraftConfig(projectName: string): Promise<string> {
  return invoke<string>('clear_minecraft_config', { projectName })
}

export async function getGameOptions(projectName: string): Promise<GameOptionsData> {
  return invoke<GameOptionsData>('get_game_options', { projectName })
}

export async function saveGameOptions(projectName: string, options: GameOptions): Promise<void> {
  return invoke('save_game_options', { projectName, options })
}

export async function saveGlobalGameOptions(options: GameOptions): Promise<void> {
  return invoke('save_global_game_options', { options })
}

export async function importGlobalGameOptions(): Promise<GameOptions | null> {
  return invoke<GameOptions | null>('import_global_game_options')
}

export async function exitLauncher(): Promise<void> {
  return invoke('exit_launcher')
}

export async function saveTheme(theme: string): Promise<LauncherConfig> {
  return invoke<LauncherConfig>('save_theme', { theme })
}

export async function saveAnimationsEnabled(animationsEnabled: boolean): Promise<LauncherConfig> {
  return invoke<LauncherConfig>('save_animations_enabled', { animationsEnabled })
}

function hexToWindowColor(hex: string): Color | null {
  const match = /^#([0-9a-fA-F]{6})$/.exec(hex.trim())
  const value = match ? Number.parseInt(match[1] ?? '', 16) : Number.NaN
  if (Number.isNaN(value)) return null
  return {
    red: (value >> 16) & 0xff,
    green: (value >> 8) & 0xff,
    blue: value & 0xff,
    alpha: 255,
  }
}

export async function setWindowBackgroundColor(hex: string): Promise<void> {
  const color = hexToWindowColor(hex)
  if (!color) {
    reportError('Не удалось применить цвет окна', new Error(`Некорректный цвет: ${hex}`))
    return
  }
  await getCurrentWebviewWindow().setBackgroundColor(color)
}

export async function initializeLauncher(parentPath: string): Promise<LauncherConfig> {
  return invoke<LauncherConfig>('initialize_launcher', { parentPath })
}

export async function initializeProject(projectName: string): Promise<ProjectConfig> {
  return invoke<ProjectConfig>('initialize_project', { projectName })
}

export async function setInitialized(): Promise<ProjectConfig> {
  return invoke<ProjectConfig>('set_initialized')
}

export async function loadInstallJournal(
  project: string,
  fingerprint: string,
  plan: string[]
): Promise<string[]> {
  return invoke<string[]>('load_install_journal', { project, fingerprint, plan })
}

export async function recordInstallStep(
  project: string,
  fingerprint: string,
  key: string
): Promise<void> {
  return invoke('record_install_step', { project, fingerprint, key })
}

export async function clearInstallJournal(project: string): Promise<void> {
  return invoke('clear_install_journal', { project })
}

export async function createServerProfile(serverUrl: string): Promise<ProjectConfig> {
  return invoke<ProjectConfig>('create_server_profile', { serverUrl })
}

export async function getServerConnectUrl(projectName: string): Promise<string> {
  return invoke<string>('get_server_connect_url', { projectName })
}

export async function createOfflineProfile(
  name: string,
  mcVersion: string,
  modLoader: ModLoaderKind,
  loaderVersion: string | null
): Promise<ProjectConfig> {
  return invoke<ProjectConfig>('create_offline_profile', {
    name,
    mcVersion,
    modLoader,
    loaderVersion,
  })
}

export async function saveCurrentProject(projectName: string): Promise<void> {
  return invoke('save_current_project', { projectName })
}

export async function deleteProject(projectName: string): Promise<LauncherConfig> {
  return invoke<LauncherConfig>('delete_project', { projectName })
}

export async function getMinecraftVersions(includeSnapshots: boolean): Promise<string[]> {
  return invoke<string[]>('get_minecraft_versions', { includeSnapshots })
}

export async function getLoaderVersions(
  modLoader: ModLoaderKind,
  mcVersion: string
): Promise<string[]> {
  return invoke<string[]>('get_loader_versions', { modLoader, mcVersion })
}

export async function authLogins(projectName: string): Promise<string[]> {
  return invoke<string[]>('auth_logins', { projectName })
}

export async function deleteAccount(projectName: string, username: string): Promise<void> {
  return invoke('delete_account', { projectName, username })
}

export async function authLogin(
  projectName: string,
  username: string,
  password: string,
  rememberMe: boolean
): Promise<void> {
  return invoke('auth_login', { projectName, username, password, rememberMe })
}

export async function authRefresh(projectName: string, username: string): Promise<void> {
  return invoke<void>('auth_refresh', { projectName, username })
}

export async function refreshManifests(): Promise<string> {
  return invoke<string>('refresh_manifests')
}

export async function authRegister(
  projectName: string,
  username: string,
  password: string
): Promise<void> {
  return invoke('auth_register', { projectName, username, password })
}

export async function changePassword(
  projectName: string,
  oldPassword: string,
  newPassword: string
): Promise<void> {
  return invoke('change_password', { projectName, oldPassword, newPassword })
}

export async function downloadJava(): Promise<void> {
  return invoke('download_java')
}

export async function downloadServerFile(): Promise<void> {
  return invoke('download_server_file')
}

export async function downloadServerAdditive(): Promise<void> {
  return invoke('download_server_additive')
}

export async function downloadMinecraft(options: GameOptions | null = null): Promise<void> {
  return invoke('download_minecraft', { options })
}

export async function downloadServerSync(): Promise<void> {
  return invoke('download_server_sync')
}

export async function fetchOptionalMods(): Promise<OptionalModEntry[]> {
  return invoke<OptionalModEntry[]>('fetch_optional_mods')
}

export async function startMinecraft(): Promise<void> {
  return invoke('start_minecraft')
}

export async function getStartupLogs(): Promise<ConsoleLog[]> {
  return invoke<ConsoleLog[]>('get_startup_logs')
}

export async function getNotificationIcon(): Promise<string | null> {
  return invoke<string | null>('get_notification_icon')
}

export async function listenGameConsole(
  callback: (log: ConsoleLog) => void
): Promise<UnlistenFn> {
  return listen<ConsoleLog>('game-console', (event) => {
    callback(event.payload)
  })
}

export async function listenLaunchSteps(
  callback: (event: StepEvent) => void
): Promise<UnlistenFn> {
  return listen<StepEvent>('launch-steps', (event) => {
    callback(event.payload)
  })
}

export async function checkFilesIntegrity(): Promise<IntegrityReport> {
  return invoke<IntegrityReport>('check_files_integrity')
}

export async function listenIntegritySteps(
  callback: (event: StepEvent) => void
): Promise<UnlistenFn> {
  return listen<StepEvent>('integrity-steps', (event) => {
    callback(event.payload)
  })
}

export async function listenJavaDownloadSteps(
  callback: (event: StepEvent) => void
): Promise<UnlistenFn> {
  return listen<StepEvent>('java-download-steps', (event) => {
    callback(event.payload)
  })
}

export async function listenGameExit(
  callback: (info: GameExitInfo) => void
): Promise<UnlistenFn> {
  return listen<GameExitInfo>('game-exit', (event) => {
    callback(event.payload)
  })
}

export async function getSessionInfo(): Promise<SessionInfo | null> {
  return invoke<SessionInfo | null>('get_session_info')
}

export async function getGameState(): Promise<string[]> {
  return invoke<string[]>('get_game_state')
}

export async function getLaunchState(): Promise<boolean> {
  return invoke<boolean>('get_launch_state')
}

export async function cancelLaunch(): Promise<boolean> {
  return invoke<boolean>('cancel_launch')
}

export async function killGameProcess(): Promise<void> {
  return invoke('kill_game_process')
}

export async function listenGameStarted(
  callback: (username: string) => void
): Promise<UnlistenFn> {
  return listen<string>('game-started', (event) => {
    callback(event.payload)
  })
}

export async function isWindowMinimized(): Promise<boolean> {
  return getCurrentWindow().isMinimized()
}

export async function minimizeWindow(): Promise<void> {
  return getCurrentWindow().minimize()
}

export async function toggleMaximizeWindow(): Promise<void> {
  return getCurrentWindow().toggleMaximize()
}

export async function closeWindow(): Promise<void> {
  return getCurrentWindow().close()
}

export async function isWindowMaximized(): Promise<boolean> {
  return getCurrentWindow().isMaximized()
}

export async function onWindowResized(callback: () => void): Promise<UnlistenFn> {
  return getCurrentWindow().onResized(() => {
    callback()
  })
}

export async function pingLauncherServer(): Promise<boolean> {
  return invoke<boolean>('ping_launcher_server')
}

export async function clearSession(): Promise<void> {
  return invoke('clear_session')
}

export async function uploadSkin(fileData: Uint8Array, model: SkinModelMode): Promise<UserContentItem> {
  return invoke<UserContentItem>('upload_skin', fileData, {
    headers: { 'Skin-Model': model },
  })
}

export async function listSkins(uuid: string): Promise<UserContentItem[]> {
  return invoke<UserContentItem[]>('list_skins', { uuid })
}

export async function deleteSkin(id: number): Promise<void> {
  return invoke('delete_skin', { id })
}

export async function setActiveSkin(id: number): Promise<void> {
  return invoke('set_active_skin', { id })
}

export async function getProfileSkin(url: string): Promise<Uint8Array> {
  const buffer = await invoke<ArrayBuffer>('get_profile_skin', { url })
  return new Uint8Array(buffer)
}

export async function readSkinFile(path: string): Promise<Uint8Array> {
  const buffer = await invoke<ArrayBuffer>('read_skin_file', { path })
  return new Uint8Array(buffer)
}

export async function saveOfflineSkin(projectName: string, fileData: Uint8Array, model: SkinModelMode): Promise<void> {
  return invoke('save_offline_skin', fileData, {
    headers: {
      'Project-Name': encodeURIComponent(projectName),
      'Skin-Model': model,
    },
  })
}

export async function getOfflineSkin(projectName: string): Promise<Uint8Array> {
  const buffer = await invoke<ArrayBuffer>('get_offline_skin', { projectName })
  return new Uint8Array(buffer)
}

export async function getOfflineSkinModel(projectName: string): Promise<SkinModelMode | null> {
  return invoke<SkinModelMode | null>('get_offline_skin_model', { projectName })
}

export async function deleteOfflineSkin(projectName: string): Promise<void> {
  return invoke('delete_offline_skin', { projectName })
}

export async function uploadModel(fileContent: string): Promise<UserContentItem> {
  return invoke<UserContentItem>('upload_model', { fileContent })
}

export async function listModels(uuid: string): Promise<UserContentItem[]> {
  return invoke<UserContentItem[]>('list_models', { uuid })
}

export async function deleteModel(id: number): Promise<void> {
  return invoke('delete_model', { id })
}

export async function savePlayerModel(projectName: string, payload: SavePlayerModelPayload): Promise<void> {
  const headers: Record<string, string> = {
    'Project-Name': encodeURIComponent(projectName),
    'Model-Name': encodeURIComponent(payload.name),
    'Model-Slim': payload.slim ? 'true' : 'false',
  }
  if (payload.format !== undefined) headers['Model-Format'] = payload.format
  if (payload.url !== null) headers['Model-Url'] = encodeURIComponent(payload.url)
  if (payload.modelId !== null) headers['Model-Id'] = payload.modelId.toString()
  return invoke('save_player_model', payload.data ?? new Uint8Array(0), { headers })
}

export async function readCpmProjectFile(path: string): Promise<Uint8Array> {
  const buffer = await invoke<ArrayBuffer>('read_cpm_project_file', { path })
  return new Uint8Array(buffer)
}

export async function takeCpmProjectPath(): Promise<string | null> {
  return invoke<string | null>('take_cpm_project_path')
}

interface FiguraAvatarDataWire {
  name: string
  authors: string[]
  description: string
  color: string | null
  model: number[]
}

export async function listFiguraAvatars(projectName: string): Promise<FiguraAvatarEntry[]> {
  return invoke<FiguraAvatarEntry[]>('list_figura_avatars', { projectName })
}

export async function readFiguraAvatar(projectName: string, avatarName: string): Promise<FiguraAvatarData> {
  const data = await invoke<FiguraAvatarDataWire>('read_figura_avatar', { projectName, avatarName })
  return { ...data, model: Uint8Array.from(data.model) }
}

export async function readFiguraArchive(path: string): Promise<Uint8Array> {
  const buffer = await invoke<ArrayBuffer>('read_figura_archive', { path })
  return new Uint8Array(buffer)
}

export async function installFiguraAvatar(
  projectName: string,
  avatarName: string,
  overwrite: boolean,
  archive: Uint8Array
): Promise<void> {
  return invoke('install_figura_avatar', archive, {
    headers: {
      'Project-Name': encodeURIComponent(projectName),
      'Avatar-Name': encodeURIComponent(avatarName),
      'Avatar-Overwrite': overwrite ? 'true' : 'false',
    },
  })
}

export async function listenCpmProjectOpen(
  callback: (path: string) => void
): Promise<UnlistenFn> {
  return listen<string>('cpm-project-open', (event) => {
    callback(event.payload)
  })
}

export async function getJavaDistributions(): Promise<JavaDistribution[]> {
  return invoke<JavaDistribution[]>('get_java_distributions')
}

export async function getJavaVersion(mcVersion: string): Promise<string> {
  return invoke('get_java_version', { mcVersion })
}

export async function downloadAlternativeJava(
  distribution: string,
  javaVersion: string | null,
  replaceDefault: boolean
): Promise<void> {
  return invoke('download_alternative_java', { distribution, javaVersion, replaceDefault })
}

export async function cancelAlternativeJava(): Promise<boolean> {
  return invoke<boolean>('cancel_alternative_java')
}

export async function modrinthSearch(payload: {
  query: string
  index: string
  categories: string[]
  offset: number
}): Promise<ModrinthSearchResult> {
  return invoke('modrinth_search', { ...payload })
}

export async function modrinthProject(id: string): Promise<ModrinthProjectDetails> {
  return invoke('modrinth_project', { id })
}

export async function modrinthInstalled(): Promise<ModrinthInstalledMod[]> {
  return invoke('modrinth_installed')
}

export async function modrinthCheckUpdates(): Promise<ModrinthUpdateCheck[]> {
  return invoke('modrinth_check_updates')
}

export async function modrinthInstall(projectId: string, versionId?: string): Promise<ModrinthInstallResult> {
  return invoke('modrinth_install', { projectId, versionId })
}

export async function modrinthUninstall(projectId: string): Promise<void> {
  return invoke('modrinth_uninstall', { projectId })
}

export async function modrinthExportPrepare(): Promise<ModrinthExportReport> {
  return invoke('modrinth_export_prepare')
}

export async function modrinthExportSave(path: string, mods: ModrinthExportMod[]): Promise<void> {
  return invoke('modrinth_export_save', { path, mods })
}

export async function modrinthImportPreview(content: string): Promise<ModrinthImportPreview> {
  return invoke('modrinth_import_preview', { content })
}

export async function modrinthImportApply(content: string, removeMissing: boolean): Promise<ModrinthImportReport> {
  return invoke('modrinth_import_apply', { content, removeMissing })
}

export async function openModsFolder(): Promise<void> {
  return invoke('open_mods_folder')
}
