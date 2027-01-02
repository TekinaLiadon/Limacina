import type { IconType } from '@/06-shared'
import type { SettingsNavItem } from '../settings-nav/useSettingsNav'

type NavigationView = 'spine' | 'bottom'

type NavigationMenuDirection = 'up' | 'down'

type NavigationItemKind = 'main' | 'label' | 'nested'

export interface NavigationInput {
  viewport: { width: number; height: number }
  debugMode: boolean
  settings: SettingsNavItem[]
  modsUpdatesCount?: number
}

interface NavigationSeed {
  key: string
  label: string
  routeName: string
  icon: IconType
}

interface SettingsSectionSeed {
  key: SettingsNavItem['key']
  label?: string
}

export interface NavigationItem {
  key: string
  label: string
  routeName: string
  icon: IconType
  isAvailable: boolean
  reason: string
  kind: NavigationItemKind
  badgeCount: number
}

export type ActiveNavigationItem = NavigationItem & { active: boolean }

export interface NavigationState {
  view: NavigationView
  showProjectTile: boolean
  showLabels: boolean
  menuDirection: NavigationMenuDirection
  settingsItems: NavigationItem[]
  bottomTabs: NavigationItem[]
  navItems: NavigationItem[]
}

const PANEL_MAX_WIDTH = 991
const LABELS_MAX_WIDTH = 575
const TILE_MIN_HEIGHT = 700

const MAIN_SEEDS: NavigationSeed[] = [
  { key: 'home', label: 'Главная', routeName: 'Accounts', icon: 'home' },
  { key: 'mods', label: 'Моды', routeName: 'Mods', icon: 'puzzle' },
]

const SETTINGS_LABEL_SEED: NavigationSeed = {
  key: 'settings',
  label: 'Настройки',
  routeName: '',
  icon: 'settings',
}

const DEBUG_SEED: NavigationSeed = {
  key: 'debug',
  label: 'Дебаг',
  routeName: 'Debug',
  icon: 'console',
}

const SETTINGS_SECTION_SEEDS: SettingsSectionSeed[] = [
  { key: 'launcher' },
  { key: 'project' },
  { key: 'game' },
  { key: 'skin', label: 'Внешний вид' },
  { key: 'account' },
]

function createItem(seed: NavigationSeed, extra: Partial<NavigationItem> = {}): NavigationItem {
  return {
    key: seed.key,
    label: seed.label,
    routeName: seed.routeName,
    icon: seed.icon,
    isAvailable: true,
    reason: '',
    kind: 'main',
    badgeCount: 0,
    ...extra,
  }
}

function createSettingsItems(settings: SettingsNavItem[]): NavigationItem[] {
  return SETTINGS_SECTION_SEEDS.flatMap((seed): NavigationItem[] => {
    const source = settings.find((item) => item.key === seed.key)
    if (source === undefined) return []
    const isAvailable = source.isAvailable || source.reason === ''
    return [
      createItem(
        {
          key: `${SETTINGS_LABEL_SEED.key}-${seed.key}`,
          label: seed.label ?? source.label,
          routeName: source.routeName,
          icon: 'settings',
        },
        {
          kind: 'nested',
          isAvailable,
          reason: isAvailable ? '' : source.reason,
        },
      ),
    ]
  })
}

export function resolveNavigation(input: NavigationInput): NavigationState {
  const { width, height } = input.viewport
  const view: NavigationView = width > PANEL_MAX_WIDTH ? 'spine' : 'bottom'
  const inSpine = view === 'spine'
  const showProjectTile = inSpine && height >= TILE_MIN_HEIGHT
  const showLabels = !(view === 'bottom' && width <= LABELS_MAX_WIDTH)
  const menuDirection: NavigationMenuDirection = inSpine ? 'up' : 'down'
  const modsUpdatesCount = Math.max(0, input.modsUpdatesCount ?? 0)

  const mainRows = MAIN_SEEDS.map((seed): NavigationItem =>
    createItem(seed, { badgeCount: seed.key === 'mods' ? modsUpdatesCount : 0 }))
  const settingsRow = createItem(SETTINGS_LABEL_SEED, { kind: 'label' })
  const settingsItems = createSettingsItems(input.settings)
  const debugRows = input.debugMode ? [createItem(DEBUG_SEED)] : []

  const navItems: NavigationItem[] = [...mainRows, settingsRow, ...settingsItems, ...debugRows]
  const bottomTabs: NavigationItem[] = [...mainRows, settingsRow, ...debugRows]

  return {
    view,
    showProjectTile,
    showLabels,
    menuDirection,
    settingsItems,
    bottomTabs,
    navItems,
  }
}
