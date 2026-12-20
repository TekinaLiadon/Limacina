interface SavedLogin {
  username: string
}

interface AuthProjectConfig {
  logins: SavedLogin[]
}

export interface LauncherConfig {
  launcherPath: string
  discordActivity: boolean
  keepOldConfigs: boolean
  downloadSpeedLimit: number | null
  autoUpdate: boolean
  systemNotifications: boolean
  debugMode: boolean
  startWithSystem: boolean
  closeAfterLaunch: boolean
  minimizeToTray: boolean
  theme: string
  animationsEnabled: boolean
  projectNames: string[]
  currentProject: string | null
  projects: Record<string, AuthProjectConfig>
  installId: string | null
}

export interface AppInitData {
  launcherName: string
  defaultParentPath: string
  launcherConfig: LauncherConfig | null
  version: string
  totalMemoryMb: number
  offlineBuild: boolean
  envProjectName: string | null
}

export interface UpdateInfo {
  version: string
}

export interface ServerStatus {
  online: number
  max: number
  version: string
}

export type StepEvent =
  | { type: 'started'; id: string; label: string }
  | { type: 'progress'; id: string; current: number; total: number }
  | { type: 'detail'; id: string; text: string }
  | { type: 'finished'; id: string; skipped: boolean }
  | { type: 'failed'; id: string; message: string }

export type ModelFormat = 'cpm' | 'bbmodel'

export interface UserContentItem {
  id: number | null
  url: string
  model?: string | null
  active?: boolean
  format?: ModelFormat
  createdAt?: string | null
}

export type SkinModelMode = 'classic' | 'slim'

export interface SessionInfo {
  uuid: string
  username: string
}

export interface ConsoleLog {
  line: string
  isError: boolean
  session: string | null
}

export interface OptionalModEntry {
  path: string
  hash: string
}

export interface ProjectConfig {
  projectName: string
  mcVersion: string
  modLoader: ModLoaderKind
  loaderVersion: string | null
  javaPath: string | null
  javaVersion: number | null
  jvmArgs: string[]
  minMemory: string
  maxMemory: string
  cpuCores: number | null
  online: boolean
  initialized: boolean
  serverUrl: string | null
  autoJoinServer: boolean
  optionalMods: string[]
  syncFolders: string[]
  additiveFolders: string[]
}

export type ModLoaderKind = 'vanilla' | 'fabric' | 'forge' | 'neoforge'

export interface JavaDistribution {
  name: string
  apiParameter: string
}

export interface JavaProbe {
  javaPath: string
  javaVersion: number
}

export interface GameExitInfo {
  success: boolean
  code: number | null
  reason: string | null
  username: string
  killedByLauncher: boolean
}

export interface IntegrityReport {
  total: number
  broken: number
  repaired: number
  missing: number
  failed: string[]
}

export type ReadinessState = 'ready' | 'not_ready' | 'error' | 'not_needed'

export interface ReadinessNode {
  state: ReadinessState
  reason: string | null
}

export interface LaunchReadiness {
  project: string
  java: ReadinessNode
  files: ReadinessNode
  mods: ReadinessNode
}

export type GameCloudsMode = 'true' | 'fast' | 'false'

export type GameChatVisibility = 'full' | 'system' | 'hidden'

export interface GameOptions {
  fov: number
  gamma: number
  renderDistance: number
  simulationDistance: number
  maxFps: number
  enableVsync: boolean
  graphicsMode: number
  mipmapLevels: number
  particles: number
  entityShadows: boolean
  ao: boolean
  renderClouds: GameCloudsMode
  fullscreen: boolean
  guiScale: number
  soundMaster: number
  soundMusic: number
  soundRecord: number
  soundWeather: number
  soundBlock: number
  soundHostile: number
  soundNeutral: number
  soundPlayer: number
  soundAmbient: number
  soundVoice: number
  chatScale: number
  chatWidth: number
  chatOpacity: number
  chatLineSpacing: number
  chatDelay: number
  textBackgroundOpacity: number
  chatVisibility: GameChatVisibility
  chatColors: boolean
  chatLinks: boolean
  chatLinksPrompt: boolean
  resourcePacks: string[]
}

export interface GameOptionsData {
  options: GameOptions
  versionReady: boolean
  availableResourcePacks: string[]
  hasGlobal: boolean
}

export interface LauncherSettingsPayload {
  discordActivity: boolean
  keepOldConfigs: boolean
  downloadSpeedLimit: number | null
  autoUpdate: boolean
  systemNotifications: boolean
  debugMode: boolean
  startWithSystem: boolean
  closeAfterLaunch: boolean
  minimizeToTray: boolean
}

export interface SavePlayerModelPayload {
  name: string
  url: string | null
  modelId: number | null
  slim: boolean
  format?: ModelFormat
  data: Uint8Array | null
}

export interface FiguraAvatarEntry {
  name: string
  authors: string[]
  description: string
  hasModel: boolean
  hasTexture: boolean
}

export interface FiguraAvatarData {
  name: string
  authors: string[]
  description: string
  color: string | null
  model: Uint8Array
}
