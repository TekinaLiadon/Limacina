import type { Ref } from 'vue'

export type {
  LauncherConfig,
  AppInitData,
  UpdateInfo,
  ServerStatus,
  StepEvent,
  UserContentItem,
  ModelFormat,
  SkinModelMode,
  SessionInfo,
  ConsoleLog,
  ProjectConfig,
  OptionalModEntry,
  ModLoaderKind,
  JavaDistribution,
  JavaProbe,
  GameExitInfo,
  IntegrityReport,
  ReadinessState,
  ReadinessNode,
  LaunchReadiness,
  GameCloudsMode,
  GameChatVisibility,
  GameOptions,
  GameOptionsData,
  LauncherSettingsPayload,
  SavePlayerModelPayload,
  FiguraAvatarEntry,
  FiguraAvatarData,
} from './ipc'

export type {
  ModrinthSearchHit,
  ModrinthSearchResult,
  ModrinthSide,
  ModrinthVersionType,
  ModrinthVersion,
  ModrinthProjectDetails,
  ModrinthInstalledMod,
  ModrinthUpdateCheck,
  ModrinthInstallResult,
  ModrinthExportMod,
  ModrinthExportReport,
  ModrinthModsetStatus,
  ModrinthModsetEntry,
  ModrinthImportPreview,
  ModrinthImportReport,
} from './modrinth'

export interface DropdownOption {
  title: string
  value: string
  img?: string
}

export type IconType = 'home' | 'referrals' | 'settings' | 'puzzle' | 'chevron-down' | 'arrow-right' | 'console' | 'copy' | 'trash' | 'upload' | 'download' | 'folder' | 'refresh' | 'lock' | 'play' | 'pause' | 'stop' | 'search' | 'moon' | 'sun' | 'plus' | 'minus' | 'rotate-left' | 'rotate-right' | 'rotate-up' | 'rotate-down' | 'auto-rotate' | 'reset-view' | 'fullscreen' | 'collapse' | 'repeat' | 'swap' | 'user'

export type NotificationTone = 'neutral' | 'success' | 'error' | 'accent'

export type ConfirmTone = 'default' | 'danger'

export interface ConfirmOptions {
  confirmLabel?: string
  cancelLabel?: string
  tone?: ConfirmTone
}

export interface SegmentedOption<K extends string = string> {
  value: K
  label: string
  count?: number | string | undefined
  tooltip?: string | undefined
  ariaLabel?: string | undefined
  disabled?: boolean | undefined
}

export interface ViewerControls {
  minZoom: number
  zoomLevel: Ref<number>
  rotationY: Ref<number>
  rotationX: Ref<number>
  autoRotate: Ref<boolean>
  fitDistance: Ref<number>
  zoomIn: () => void
  zoomOut: () => void
  rotateLeft: () => void
  rotateRight: () => void
  rotateUp: () => void
  rotateDown: () => void
  resetZoom: () => void
  resetView: () => void
}
