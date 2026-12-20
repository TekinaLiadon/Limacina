import type {
  GameExitInfo,
  LauncherConfig,
  ProjectConfig,
} from '@/06-shared'

export const makeLauncherConfig = (overrides: Partial<LauncherConfig> = {}): LauncherConfig => ({
  launcherPath: '/games/limacina',
  installId: null,
  discordActivity: false,
  keepOldConfigs: true,
  downloadSpeedLimit: null,
  autoUpdate: false,
  systemNotifications: true,
  debugMode: false,
  startWithSystem: false,
  closeAfterLaunch: false,
  minimizeToTray: true,
  theme: 'default-dark',
  animationsEnabled: true,
  projectNames: ['proj'],
  currentProject: 'proj',
  projects: {},
  ...overrides,
})

export const makeGameExitInfo = (overrides: Partial<GameExitInfo> = {}): GameExitInfo => ({
  success: false,
  code: 1,
  reason: null,
  username: 'Steve',
  killedByLauncher: false,
  ...overrides,
})

export const makeProjectConfig = (overrides: Partial<ProjectConfig> = {}): ProjectConfig => ({
  projectName: 'proj',
  mcVersion: '1.20.1',
  modLoader: 'vanilla',
  loaderVersion: null,
  javaPath: null,
  javaVersion: null,
  jvmArgs: [],
  minMemory: '512',
  maxMemory: '4096',
  cpuCores: null,
  online: true,
  initialized: true,
  serverUrl: null,
  autoJoinServer: false,
  optionalMods: [],
  syncFolders: ['mods'],
  additiveFolders: [],
  ...overrides,
})
