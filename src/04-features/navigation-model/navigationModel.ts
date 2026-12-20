import type { IconType } from '@/06-shared'
import type { SettingsNavItem } from '../settings-nav/useSettingsNav'

interface NavigationViewport {
  width: number
  height: number
}

type NavigationView = 'spine' | 'bottom'

type NavigationRhythm = 'normal' | 'tight'

type NavigationMenuDirection = 'up' | 'down'

type NavigationItemKind = 'main' | 'label' | 'nested'

type NavigationSettingsSource = SettingsNavItem

export interface NavigationInput {
  viewport: NavigationViewport
  routeName: string
  debugMode: boolean
  settings: NavigationSettingsSource[]
  modsUpdatesCount?: number
}

export interface NavigationItem {
  key: string
  label: string
  routeName: string
  icon: IconType
  isAvailable: boolean
  reason: string
  nested: boolean
  kind: NavigationItemKind
  badgeCount: number
}

export interface NavigationState {
  view: NavigationView
  rhythm: NavigationRhythm
  showProjectTile: boolean
  showLabels: boolean
  menuDirection: NavigationMenuDirection
  mainRows: NavigationItem[]
  settingsItems: NavigationItem[]
  bottomTabs: NavigationItem[]
  debugVisible: boolean
  reachableRoutes: string[]
  navItems: NavigationItem[]
}

interface NavigationMainSeed {
  key: string
  label: string
  routeName: string
  icon: IconType
}

interface NavigationSectionSeed {
  key: SettingsNavItem['key']
  label: string
  routeName: string
}

const PANEL_MAX_WIDTH = 991
const LABELS_MAX_WIDTH = 575
const TILE_MIN_HEIGHT = 700
const MIN_WINDOW_WIDTH = 520
const MIN_WINDOW_HEIGHT = 560

const MAIN_SEEDS: NavigationMainSeed[] = [
  { key: 'home', label: 'Главная', routeName: 'Accounts', icon: 'home' },
  { key: 'mods', label: 'Моды', routeName: 'Mods', icon: 'puzzle' },
]

const SECTION_SEEDS: NavigationSectionSeed[] = [
  { key: 'launcher', label: 'Лаунчер', routeName: 'SettingsLauncher' },
  { key: 'project', label: 'Проект', routeName: 'SettingsProject' },
  { key: 'game', label: 'Игра', routeName: 'SettingsGame' },
  { key: 'skin', label: 'Внешний вид', routeName: 'SettingsSkin' },
  { key: 'account', label: 'Аккаунт', routeName: 'SettingsAccount' },
]

const SETTINGS_LABEL_KEY = 'settings'
const SETTINGS_LABEL = 'Настройки'
const DEBUG_KEY = 'debug'
const DEBUG_LABEL = 'Дебаг'
const DEBUG_ROUTE = 'Debug'

function createMainRow(seed: NavigationMainSeed, modsUpdatesCount: number): NavigationItem {
  return {
    key: seed.key,
    label: seed.label,
    routeName: seed.routeName,
    icon: seed.icon,
    isAvailable: true,
    reason: '',
    nested: false,
    kind: 'main',
    badgeCount: seed.key === 'mods' ? modsUpdatesCount : 0,
  }
}

function createSettingsLabelRow(): NavigationItem {
  return {
    key: SETTINGS_LABEL_KEY,
    label: SETTINGS_LABEL,
    routeName: '',
    icon: 'settings',
    isAvailable: true,
    reason: '',
    nested: false,
    kind: 'label',
    badgeCount: 0,
  }
}

function createDebugRow(): NavigationItem {
  return {
    key: DEBUG_KEY,
    label: DEBUG_LABEL,
    routeName: DEBUG_ROUTE,
    icon: 'console',
    isAvailable: true,
    reason: '',
    nested: false,
    kind: 'main',
    badgeCount: 0,
  }
}

function indexSettingsSources(settings: NavigationSettingsSource[]): Map<SettingsNavItem['key'], SettingsNavItem> {
  const sources = new Map<SettingsNavItem['key'], SettingsNavItem>()
  for (const item of settings) {
    if (!sources.has(item.key)) sources.set(item.key, item)
  }
  return sources
}

function createSettingsItems(settings: NavigationSettingsSource[]): NavigationItem[] {
  const sources = indexSettingsSources(settings)
  return SECTION_SEEDS.flatMap((seed): NavigationItem[] => {
    const source = sources.get(seed.key)
    if (source === undefined) return []
    const isAvailable = source.isAvailable || source.reason === ''
    return [
      {
        key: `${SETTINGS_LABEL_KEY}-${seed.key}`,
        label: seed.label,
        routeName: seed.routeName,
        icon: 'settings',
        isAvailable,
        reason: isAvailable ? '' : source.reason,
        nested: true,
        kind: 'nested',
        badgeCount: 0,
      },
    ]
  })
}

function collectReachableRoutes(navItems: NavigationItem[]): string[] {
  const routes = new Set<string>()
  for (const item of navItems) {
    if (item.isAvailable && item.routeName !== '') routes.add(item.routeName)
  }
  return [...routes]
}

export function resolveNavigation(input: NavigationInput): NavigationState {
  const width = Math.max(MIN_WINDOW_WIDTH, input.viewport.width)
  const height = Math.max(MIN_WINDOW_HEIGHT, input.viewport.height)

  const view: NavigationView = width > PANEL_MAX_WIDTH ? 'spine' : 'bottom'
  const inSpine = view === 'spine'
  const showProjectTile = inSpine && height >= TILE_MIN_HEIGHT
  const rhythm: NavigationRhythm = inSpine && height < TILE_MIN_HEIGHT ? 'tight' : 'normal'
  const showLabels = !(view === 'bottom' && width <= LABELS_MAX_WIDTH)
  const menuDirection: NavigationMenuDirection = inSpine ? 'up' : 'down'
  const modsUpdatesCount = Math.max(0, input.modsUpdatesCount ?? 0)

  const mainRows = MAIN_SEEDS.map((seed) => createMainRow(seed, modsUpdatesCount))
  const settingsLabelRow = createSettingsLabelRow()
  const settingsItems = createSettingsItems(input.settings)
  const debugVisible = input.debugMode
  const debugRows = debugVisible ? [createDebugRow()] : []

  const navItems: NavigationItem[] = [...mainRows, settingsLabelRow, ...settingsItems, ...debugRows]
  const bottomTabs: NavigationItem[] = [...mainRows, settingsLabelRow, ...debugRows]

  return {
    view,
    rhythm,
    showProjectTile,
    showLabels,
    menuDirection,
    mainRows,
    settingsItems,
    bottomTabs,
    debugVisible,
    reachableRoutes: collectReachableRoutes(navItems),
    navItems,
  }
}
