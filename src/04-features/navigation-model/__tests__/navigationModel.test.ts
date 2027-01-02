import { describe, expect, it } from 'vitest'
import {
  assert,
  boolean,
  check,
  constant,
  integer,
  oneof,
  property,
  record,
  shuffledSubarray,
  string,
} from 'fast-check'
import { resolveNavigation, type NavigationInput, type NavigationItem, type NavigationState } from '../navigationModel'
import type { SettingsNavItem } from '../../settings-nav/useSettingsNav'

const PANEL_MAX_WIDTH = 991
const SPINE_MIN_WIDTH = 992
const LABELS_MAX_WIDTH = 575
const TILE_MIN_HEIGHT = 700

const SECTION_KEYS = ['launcher', 'project', 'game', 'account', 'skin', 'model'] as const
type SectionKey = (typeof SECTION_KEYS)[number]

const NAV_KEYS = ['launcher', 'project', 'game', 'skin', 'account'] as const

const SECTION_LABELS: Record<SectionKey, string> = {
  launcher: 'Лаунчер',
  project: 'Проект',
  game: 'Игра',
  account: 'Аккаунт',
  skin: 'Скин',
  model: 'Модель',
}

const NAV_LABELS: Record<(typeof NAV_KEYS)[number], string> = {
  launcher: 'Лаунчер',
  project: 'Проект',
  game: 'Игра',
  skin: 'Внешний вид',
  account: 'Аккаунт',
}

const SECTION_ROUTES: Record<SectionKey, string> = {
  launcher: 'SettingsLauncher',
  project: 'SettingsProject',
  game: 'SettingsGame',
  account: 'SettingsAccount',
  skin: 'SettingsSkin',
  model: 'SettingsModel',
}

interface SectionSpec {
  isAvailable: boolean
  reason: string
}

const availableSpecs: Record<SectionKey, SectionSpec> = {
  launcher: { isAvailable: true, reason: '' },
  project: { isAvailable: true, reason: '' },
  game: { isAvailable: true, reason: '' },
  account: { isAvailable: true, reason: '' },
  skin: { isAvailable: true, reason: '' },
  model: { isAvailable: true, reason: '' },
}

const sectionsFrom = (
  specs: Record<SectionKey, SectionSpec>,
  order: readonly SectionKey[] = SECTION_KEYS,
  labels: Partial<Record<SectionKey, string>> = {},
): SettingsNavItem[] =>
  order.map((key): SettingsNavItem => ({
    key,
    label: labels[key] ?? SECTION_LABELS[key],
    routeName: SECTION_ROUTES[key],
    isAvailable: specs[key].isAvailable,
    reason: specs[key].reason,
  }))

const makeInput = (overrides: Partial<NavigationInput> = {}): NavigationInput => ({
  viewport: { width: 1440, height: 900 },
  debugMode: true,
  settings: sectionsFrom(availableSpecs),
  modsUpdatesCount: 0,
  ...overrides,
})

const rowByRoute = (state: NavigationState, routeName: string): NavigationItem | undefined =>
  state.navItems.find((item) => item.routeName === routeName)

const nestedRows = (state: NavigationState): NavigationItem[] =>
  state.navItems.filter((item) => item.kind === 'nested')


const availableRoutes = (state: NavigationState): string[] =>
  [...new Set(
    state.navItems
      .filter((item) => item.isAvailable && item.routeName !== '')
      .map((item) => item.routeName),
  )].sort()

const availableLabels = (state: NavigationState): string[] =>
  state.navItems
    .filter((item) => item.isAvailable)
    .map((item) => item.label)
    .sort()

const expectSingleView = (state: NavigationState, width: number): void => {
  expect(['spine', 'bottom']).toContain(state.view)
  expect(state.view).toBe(width > PANEL_MAX_WIDTH ? 'spine' : 'bottom')
}

const expectSameReachableSet = (left: NavigationState, right: NavigationState): void => {
  expect(availableRoutes(left)).toEqual(availableRoutes(right))
  expect(availableLabels(left)).toEqual(availableLabels(right))
}

const expectNormalizedReasons = (state: NavigationState, sources: SettingsNavItem[]): void => {
  for (const row of nestedRows(state)) {
    const source = sources.find((item) => item.routeName === row.routeName)
    expect(source).toBeDefined()
    if (row.isAvailable) {
      expect(row.reason).toBe('')
    } else {
      expect(row.reason).not.toBe('')
      expect(row.reason).toBe(source?.reason)
    }
  }
}

const expectSettingsFromInput = (state: NavigationState, sources: SettingsNavItem[]): void => {
  const expected: NavigationItem[] = []
  for (const key of NAV_KEYS) {
    const source = sources.find((item) => item.key === key)
    if (source === undefined) continue
    const isAvailable = source.isAvailable || source.reason === ''
    expected.push({
      key: `settings-${key}`,
      label: key === 'skin' ? NAV_LABELS.skin : source.label,
      routeName: source.routeName,
      icon: 'settings',
      isAvailable,
      reason: isAvailable ? '' : source.reason,
      kind: 'nested',
      badgeCount: 0,
    })
  }
  expect(nestedRows(state)).toEqual(expected)
  expect(state.settingsItems).toEqual(expected)
}

const expectTile = (state: NavigationState, width: number, height: number): void => {
  const inSpine = width > PANEL_MAX_WIDTH
  expect(state.showProjectTile).toBe(inSpine && height >= TILE_MIN_HEIGHT)
}

const expectDebugAndLabels = (state: NavigationState, width: number, debugMode: boolean): void => {
  expect(state.navItems.some((item) => item.routeName === 'Debug')).toBe(debugMode)
  expect(state.showLabels).toBe(!(state.view === 'bottom' && width <= LABELS_MAX_WIDTH))
}

const expectModsBadge = (state: NavigationState, expected: number): void => {
  const mods = rowByRoute(state, 'Mods')
  expect(mods).toBeDefined()
  expect(mods?.badgeCount).toBe(expected)
  expect(typeof mods?.badgeCount).toBe('number')
}

const expectOrderedNavItems = (
  state: NavigationState,
  debugVisible: boolean,
): void => {
  const labelRows = state.navItems.filter((item) => item.kind === 'label')
  expect(labelRows).toHaveLength(1)
  const [label] = labelRows
  expect(label?.label).toBe('Настройки')
  expect(label?.routeName).toBe('')
  expect(label?.isAvailable).toBe(true)
  expect(label?.reason).toBe('')
  expect(label?.icon).toBe('settings')

  const labelIndex = state.navItems.findIndex((item) => item.kind === 'label')
  const leading = state.navItems.slice(0, labelIndex)
  expect(leading.map((item) => item.routeName)).toEqual(['Accounts', 'Mods'])
  expect(leading.every((item) => item.kind === 'main')).toBe(true)

  const tail = state.navItems.slice(labelIndex + 1)
  expect(tail.filter((item) => item.routeName === 'Debug')).toHaveLength(debugVisible ? 1 : 0)
  if (debugVisible) {
    expect(tail[tail.length - 1]?.routeName).toBe('Debug')
  }
  const nested = tail.filter((item) => item.routeName !== 'Debug')
  expect(nested.every((item) => item.kind === 'nested')).toBe(true)
  expect(nested.map((item) => item.key)).toEqual(NAV_KEYS.map((key) => `settings-${key}`))
  expect(nested.map((item) => item.label)).toEqual(NAV_KEYS.map((key) => NAV_LABELS[key]))

  for (const item of state.navItems) {
    expect(item.key).not.toBe('')
    expect(item.icon).not.toBe('')
  }
}

const WIDTH = integer({ min: 0, max: 2560 })
const HEIGHT = integer({ min: 0, max: 1600 })
const MODS_UPDATES = integer({ min: 0, max: 99 })
const WIDTH_SIDES = oneof(
  integer({ min: 0, max: PANEL_MAX_WIDTH }),
  integer({ min: SPINE_MIN_WIDTH, max: 2560 }),
)
const sectionSpec = record({
  isAvailable: boolean(),
  reason: oneof(constant(''), string({ minLength: 1 })),
})
const sectionSpecs = record({
  launcher: sectionSpec,
  project: sectionSpec,
  game: sectionSpec,
  account: sectionSpec,
  skin: sectionSpec,
  model: sectionSpec,
})
const SECTION_ORDER = shuffledSubarray([...SECTION_KEYS], {
  minLength: SECTION_KEYS.length,
  maxLength: SECTION_KEYS.length,
})

describe('resolveNavigation: примеры TC-25-TC-29', () => {
  it('TC-25 держит ровно один вид навигации по порогу 991', () => {
    const cases: [number, NavigationState['view']][] = [
      [0, 'bottom'],
      [519, 'bottom'],
      [520, 'bottom'],
      [575, 'bottom'],
      [991, 'bottom'],
      [992, 'spine'],
      [1440, 'spine'],
      [2560, 'spine'],
    ]

    for (const [width, view] of cases) {
      expect(resolveNavigation(makeInput({ viewport: { width, height: 900 } })).view).toBe(view)
    }
  })

  it('TC-26 отдаёт одинаковый набор достижимых маршрутов и подписей в обоих видах', () => {
    const settings = sectionsFrom({
      ...availableSpecs,
      project: { isAvailable: false, reason: 'Проект ещё не инициализирован' },
    })
    const spine = resolveNavigation(makeInput({ viewport: { width: 1440, height: 900 }, settings }))
    const panel = resolveNavigation(makeInput({ viewport: { width: 960, height: 640 }, settings }))

    expect(spine.view).toBe('spine')
    expect(panel.view).toBe('bottom')
    expectSameReachableSet(spine, panel)
  })

  it('TC-27 оставляет причину только у заблокированного и берёт её из входа дословно', () => {
    const settings = sectionsFrom({
      launcher: { isAvailable: true, reason: '' },
      project: { isAvailable: false, reason: 'Проект ещё не инициализирован' },
      game: { isAvailable: false, reason: '' },
      account: { isAvailable: false, reason: 'Недоступно в офлайн-режиме' },
      skin: { isAvailable: true, reason: 'Требуется авторизация' },
      model: { isAvailable: true, reason: '' },
    })
    const state = resolveNavigation(makeInput({ settings }))

    expect(rowByRoute(state, 'SettingsProject')).toMatchObject({
      isAvailable: false,
      reason: 'Проект ещё не инициализирован',
    })
    expect(rowByRoute(state, 'SettingsGame')).toMatchObject({ isAvailable: true, reason: '' })
    expect(rowByRoute(state, 'SettingsSkin')).toMatchObject({ isAvailable: true, reason: '' })
    expect(rowByRoute(state, 'SettingsAccount')).toMatchObject({
      isAvailable: false,
      reason: 'Недоступно в офлайн-режиме',
    })
  })

  it('TC-28 показывает Дебаг только по debugMode, а у Модов отдаёт число обновлений', () => {
    const withoutDebug = resolveNavigation(makeInput({ debugMode: false }))
    expect(rowByRoute(withoutDebug, 'Debug')).toBeUndefined()

    const withDebug = resolveNavigation(makeInput({ debugMode: true }))
    expect(withDebug.navItems[withDebug.navItems.length - 1]).toMatchObject({
      label: 'Дебаг',
      routeName: 'Debug',
      icon: 'console',
    })

    for (const width of [520, 1440]) {
      expectModsBadge(
        resolveNavigation(makeInput({ viewport: { width, height: 900 }, modsUpdatesCount: 4 })),
        4,
      )
    }
  })

  it('TC-17: отдаёт badgeCount у Модов из modsUpdatesCount в обоих видах', () => {
    const spine = resolveNavigation(makeInput({ viewport: { width: 1440, height: 900 }, modsUpdatesCount: 3 }))
    const bottom = resolveNavigation(makeInput({ viewport: { width: 960, height: 640 }, modsUpdatesCount: 3 }))

    expectModsBadge(spine, 3)
    expectModsBadge(bottom, 3)
    expect(rowByRoute(spine, 'Accounts')?.badgeCount).toBe(0)
    expect(rowByRoute(spine, 'SettingsLauncher')?.badgeCount).toBe(0)
    expect(rowByRoute(bottom, 'Accounts')?.badgeCount).toBe(0)
  })

  it('TC-17: при нуле или отсутствии modsUpdatesCount badgeCount равен 0', () => {
    expectModsBadge(resolveNavigation(makeInput({ modsUpdatesCount: 0 })), 0)

    const withoutCount: NavigationInput = { ...makeInput() }
    delete withoutCount.modsUpdatesCount
    expectModsBadge(resolveNavigation(withoutCount), 0)
  })

  it('TC-13: пункт Моды остаётся в обоих видах навигации', () => {
    for (const width of [520, 960, 1440]) {
      for (const debugMode of [false, true]) {
        const state = resolveNavigation(makeInput({ viewport: { width, height: 900 }, debugMode }))
        expect(state.navItems.some((item) => item.routeName === 'Mods')).toBe(true)
        expect(state.navItems.filter((item) => item.kind === 'main').some((item) => item.routeName === 'Mods')).toBe(true)
        expect(state.bottomTabs.some((item) => item.routeName === 'Mods')).toBe(true)
      }
    }
  })

  it('TC-29 сообщает направление меню и плитку по высоте 700', () => {
    expect(resolveNavigation(makeInput({ viewport: { width: 992, height: 900 } }))).toMatchObject({
      view: 'spine',
      menuDirection: 'up',
      showProjectTile: true,
      showLabels: true,
    })
    expect(resolveNavigation(makeInput({ viewport: { width: 992, height: 700 } })).showProjectTile).toBe(true)
    expect(resolveNavigation(makeInput({ viewport: { width: 992, height: 699 } })).showProjectTile).toBe(false)
    expect(resolveNavigation(makeInput({ viewport: { width: 991, height: 900 } }))).toMatchObject({
      view: 'bottom',
      menuDirection: 'down',
      showProjectTile: false,
    })
    expect(resolveNavigation(makeInput({ viewport: { width: 575, height: 900 } })).showLabels).toBe(false)
    expect(resolveNavigation(makeInput({ viewport: { width: 576, height: 900 } })).showLabels).toBe(true)
  })

  it('собирает navItems в базовом порядке из пяти разделов настроек и не вводит Модель', () => {
    const order: SectionKey[] = ['model', 'skin', 'account', 'game', 'project', 'launcher']
    const settings = sectionsFrom(availableSpecs, order, { launcher: 'Старт' })
    const state = resolveNavigation(makeInput({ settings, debugMode: true }))

    expect(state.navItems.map((item) => item.label)).toEqual([
      'Главная',
      'Моды',
      'Настройки',
      'Старт',
      'Проект',
      'Игра',
      'Внешний вид',
      'Аккаунт',
      'Дебаг',
    ])
    expect(rowByRoute(state, 'SettingsSkin')?.label).toBe('Внешний вид')
    expect(rowByRoute(state, 'SettingsModel')).toBeUndefined()
    expect(state.navItems.some((item) => item.key === 'settings-model')).toBe(false)
    expectSettingsFromInput(state, settings)
  })

  it('нормализует вырожденный вход', () => {
    expect(resolveNavigation(makeInput({ viewport: { width: 0, height: 0 } }))).toMatchObject({
      view: 'bottom',
      showLabels: false,
      showProjectTile: false,
    })
    expect(resolveNavigation(makeInput({ viewport: { width: 100000, height: 100000 } })).view).toBe('spine')
    expect(resolveNavigation(makeInput({ viewport: { width: 1440, height: 0 } }))).toMatchObject({
      view: 'spine',
      showProjectTile: false,
    })

    const empty = resolveNavigation(makeInput({ settings: [] }))
    expect(empty.settingsItems).toEqual([])
    expect(nestedRows(empty)).toEqual([])

    const duplicated: SettingsNavItem[] = [
      { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: false, reason: 'Недоступно в офлайн-режиме' },
      { key: 'launcher', label: 'Лаунчер', routeName: 'SettingsLauncher', isAvailable: true, reason: '' },
      { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: true, reason: '' },
      { key: 'project', label: 'Проект', routeName: 'SettingsProject', isAvailable: true, reason: '' },
    ]
    const deduped = resolveNavigation(makeInput({ settings: duplicated }))
    expect(nestedRows(deduped).filter((item) => item.routeName === 'SettingsGame')).toHaveLength(1)
    expect(nestedRows(deduped)).toHaveLength(3)
    expect(rowByRoute(deduped, 'SettingsGame')).toMatchObject({
      isAvailable: false,
      reason: 'Недоступно в офлайн-режиме',
    })
    expectSettingsFromInput(deduped, duplicated)

    const lockedWithoutReason = sectionsFrom({ ...availableSpecs, project: { isAvailable: false, reason: '' } })
    expect(rowByRoute(resolveNavigation(makeInput({ settings: lockedWithoutReason })), 'SettingsProject')).toMatchObject({
      isAvailable: true,
      reason: '',
    })

    const availableWithReason = sectionsFrom({ ...availableSpecs, skin: { isAvailable: true, reason: 'Требуется авторизация' } })
    expect(rowByRoute(resolveNavigation(makeInput({ settings: availableWithReason })), 'SettingsSkin')).toMatchObject({
      isAvailable: true,
      reason: '',
    })
  })
})

describe('INV-217-1: ровно один вид навигации', () => {
  it('INV-217-1: корешок при ширине больше 991, нижняя панель иначе', () => {
    assert(
      property(WIDTH, HEIGHT, (width, height) => {
        expectSingleView(resolveNavigation(makeInput({ viewport: { width, height } })), width)
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-1 краснеет на подсаженном нарушении порога', () => {
    const violating = (input: NavigationInput): NavigationState => {
      const state = resolveNavigation(input)
      return { ...state, view: state.view === 'spine' ? 'bottom' : 'spine' }
    }

    const run = check(
      property(WIDTH, HEIGHT, (width, height) => {
        expectSingleView(violating(makeInput({ viewport: { width, height } })), width)
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-2: одинаковый набор достижимого в двух видах', () => {
  it('INV-217-2: маршруты и подписи совпадают в корешке и нижней панели', () => {
    assert(
      property(WIDTH, HEIGHT, boolean(), sectionSpecs, (width, height, debugMode, specs) => {
        const otherWidth = width > PANEL_MAX_WIDTH ? PANEL_MAX_WIDTH : SPINE_MIN_WIDTH
        const left = resolveNavigation(
          makeInput({ viewport: { width, height }, debugMode, settings: sectionsFrom(specs) }),
        )
        const right = resolveNavigation(
          makeInput({
            viewport: { width: otherWidth, height },
            debugMode,
            settings: sectionsFrom(specs),
          }),
        )

        expect(left.view).not.toBe(right.view)
        expectSameReachableSet(left, right)
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-2 краснеет на подсаженном нарушении набора маршрутов', () => {
    const violating = (state: NavigationState): NavigationState => ({
      ...state,
      navItems: [...state.navItems, { ...state.navItems[0]!, routeName: 'PlantedRoute' }],
    })

    const run = check(
      property(WIDTH, HEIGHT, boolean(), sectionSpecs, (width, height, debugMode, specs) => {
        const otherWidth = width > PANEL_MAX_WIDTH ? PANEL_MAX_WIDTH : SPINE_MIN_WIDTH
        const left = resolveNavigation(
          makeInput({ viewport: { width, height }, debugMode, settings: sectionsFrom(specs) }),
        )
        const right = violating(
          resolveNavigation(
            makeInput({
              viewport: { width: otherWidth, height },
              debugMode,
              settings: sectionsFrom(specs),
            }),
          ),
        )

        expectSameReachableSet(left, right)
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-3: нормализация причин блокировки', () => {
  it('INV-217-3: причина только у заблокированного раздела и совпадает с входной', () => {
    assert(
      property(sectionSpecs, (specs) => {
        const sources = sectionsFrom(specs)
        expectNormalizedReasons(resolveNavigation(makeInput({ settings: sources })), sources)
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-3 краснеет на замке без причины', () => {
    const violating = (state: NavigationState): NavigationState => {
      let planted = false
      return {
        ...state,
        navItems: state.navItems.map((item) => {
          if (planted || item.kind !== 'nested') return item
          planted = true
          return { ...item, isAvailable: false, reason: '' }
        }),
      }
    }

    const run = check(
      property(sectionSpecs, (specs) => {
        const sources = sectionsFrom(specs)
        expectNormalizedReasons(violating(resolveNavigation(makeInput({ settings: sources }))), sources)
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-4: вложенные пункты — фиксированный набор из пяти разделов', () => {
  it('INV-217-4: порядок и подписи базовые, маршруты и причины берутся из settings', () => {
    assert(
      property(sectionSpecs, SECTION_ORDER, (specs, order) => {
        const sources = sectionsFrom(specs, order)
        const state = resolveNavigation(makeInput({ settings: sources }))

        expectSettingsFromInput(state, sources)
        expect(nestedRows(state)).toHaveLength(NAV_KEYS.length)
        expect(nestedRows(state).some((item) => item.routeName === 'SettingsModel')).toBe(false)
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-4 краснеет на перевёрнутом порядке вложенных пунктов', () => {
    const violating = (state: NavigationState): NavigationState =>
      ({ ...state, navItems: [...state.navItems].reverse() })

    const run = check(
      property(sectionSpecs, SECTION_ORDER, (specs, order) => {
        const sources = sectionsFrom(specs, order)
        expectSettingsFromInput(violating(resolveNavigation(makeInput({ settings: sources }))), sources)
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-5: плитка по высоте 700', () => {
  it('INV-217-5: плитка в корешке на высоте от 700 и скрыта ниже', () => {
    assert(
      property(HEIGHT, WIDTH_SIDES, (height, width) => {
        expectTile(resolveNavigation(makeInput({ viewport: { width, height } })), width, height)
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-5 краснеет на подмене видимости плитки', () => {
    const violating = (state: NavigationState): NavigationState => ({
      ...state,
      showProjectTile: !state.showProjectTile,
    })

    const run = check(
      property(HEIGHT, WIDTH_SIDES, (height, width) => {
        expectTile(violating(resolveNavigation(makeInput({ viewport: { width, height } }))), width, height)
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-6: Дебаг по признаку и подписи по ширине', () => {
  it('INV-217-6: Дебаг виден по debugMode, подписи скрыты на панели до 575', () => {
    assert(
      property(boolean(), WIDTH, (debugMode, width) => {
        expectDebugAndLabels(
          resolveNavigation(makeInput({ viewport: { width, height: 900 }, debugMode })),
          width,
          debugMode,
        )
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-6 краснеет на подмене видимости Дебага и подписей', () => {
    const violating = (state: NavigationState, debugMode: boolean): NavigationState => ({
      ...state,
      navItems: debugMode
        ? state.navItems.filter((item) => item.routeName !== 'Debug')
        : [...state.navItems, { ...state.navItems[0]!, key: 'planted-debug', routeName: 'Debug' }],
      showLabels: !state.showLabels,
    })

    const run = check(
      property(boolean(), WIDTH, (debugMode, width) => {
        expectDebugAndLabels(
          violating(resolveNavigation(makeInput({ viewport: { width, height: 900 }, debugMode })), debugMode),
          width,
          debugMode,
        )
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-7: числовой badgeCount Модов', () => {
  it('INV-217-7: badgeCount у Модов равен modsUpdatesCount в любом виде и на любом размере', () => {
    assert(
      property(WIDTH, HEIGHT, boolean(), MODS_UPDATES, (width, height, debugMode, modsUpdatesCount) => {
        expectModsBadge(
          resolveNavigation(makeInput({ viewport: { width, height }, debugMode, modsUpdatesCount })),
          modsUpdatesCount,
        )
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-7 краснеет на подменённом числе обновлений', () => {
    const violating = (state: NavigationState, expected: number): NavigationState => ({
      ...state,
      navItems: state.navItems.map((item) => (item.routeName === 'Mods'
        ? ({ ...item, badgeCount: expected + 1 } as unknown as NavigationItem)
        : item)),
    })

    const run = check(
      property(WIDTH, HEIGHT, boolean(), MODS_UPDATES, (width, height, debugMode, modsUpdatesCount) => {
        expectModsBadge(
          violating(
            resolveNavigation(makeInput({ viewport: { width, height }, debugMode, modsUpdatesCount })),
            modsUpdatesCount,
          ),
          modsUpdatesCount,
        )
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-217-8: структура и порядок navItems', () => {
  it('INV-217-8: main до заголовка Настройки, вложенные после, Дебаг последним', () => {
    assert(
      property(WIDTH, HEIGHT, boolean(), sectionSpecs, SECTION_ORDER, (width, height, debugMode, specs, order) => {
        const sources = sectionsFrom(specs, order)
        expectOrderedNavItems(
          resolveNavigation(
            makeInput({ viewport: { width, height }, debugMode, settings: sources }),
          ),
          debugMode,
        )
      }),
      { numRuns: 100 },
    )
  })

  it('INV-217-8 краснеет на маршруте у строки заголовка', () => {
    const violating = (state: NavigationState): NavigationState => ({
      ...state,
      navItems: state.navItems.map((item) => (item.kind === 'label' ? { ...item, routeName: 'Accounts' } : item)),
    })

    const run = check(
      property(WIDTH, HEIGHT, boolean(), sectionSpecs, SECTION_ORDER, (width, height, debugMode, specs, order) => {
        const sources = sectionsFrom(specs, order)
        expectOrderedNavItems(
          violating(
            resolveNavigation(
              makeInput({ viewport: { width, height }, debugMode, settings: sources }),
            ),
          ),
          debugMode,
        )
      }),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})
