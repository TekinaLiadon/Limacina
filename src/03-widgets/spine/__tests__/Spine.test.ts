import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount, type DOMWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { useAccountsStore } from '@/05-entities'
import type { IconType } from '@/06-shared'
import Spine from '../Spine.vue'

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  Icon: {
    props: ['type'],
    template: '<span class="icon-stub" :data-icon="type" />',
  },
  generateIdenticon: vi.fn((username: string): string => `data:image/png;base64,${username}`),
}))

interface NavItem {
  key: string
  label: string
  routeName: string
  icon: IconType
  isAvailable: boolean
  reason: string
  kind: 'main' | 'label' | 'nested'
  badgeCount: number
  active: boolean
}

interface SpineProps {
  items: NavItem[]
  project: string
  projectVersion: string
  accountName: string
  projectDisplay: 'tile' | 'key'
}

const SPINE_PATH = 'src/03-widgets/spine/Spine.vue'
const MIXINS_PATH = 'src/01-app/assets/mixins.scss'
const COLORS_PATH = 'src/01-app/assets/colors.scss'

const PROJECT = 'Cordelia'
const PROJECT_VERSION = '1.21.4 Fabric 0.16.9'
const ACCOUNT_NAME = 'Tekina'

const readSource = (relativePath: string): string => readFileSync(join(process.cwd(), relativePath), 'utf-8')

const styleSource = (): string =>
  readSource(SPINE_PATH).match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const buildItem = (overrides: Partial<NavItem> & Pick<NavItem, 'key' | 'label'>): NavItem => ({
  routeName: '',
  icon: 'home',
  isAvailable: true,
  reason: '',
  kind: 'main',
  badgeCount: 0,
  active: false,
  ...overrides,
})

const NAV_ITEMS: NavItem[] = [
  buildItem({ key: 'home', label: 'Главная', routeName: 'Accounts', icon: 'home' }),
  buildItem({ key: 'mods', label: 'Моды', routeName: 'Mods', icon: 'puzzle', badgeCount: 2 }),
  buildItem({ key: 'settings-label', label: 'Настройки', icon: 'settings', kind: 'label' }),
  buildItem({ key: 'launcher', label: 'Лаунчер', routeName: 'SettingsLauncher', icon: 'settings', kind: 'nested' }),
  buildItem({ key: 'project', label: 'Проект', routeName: 'SettingsProject', icon: 'settings', kind: 'nested' }),
  buildItem({ key: 'game', label: 'Игра', routeName: 'SettingsGame', icon: 'settings', kind: 'nested' }),
  buildItem({ key: 'appearance', label: 'Внешний вид', routeName: 'SettingsSkin', icon: 'settings', kind: 'nested' }),
  buildItem({ key: 'account', label: 'Аккаунт', routeName: 'SettingsAccount', icon: 'settings', kind: 'nested' }),
  buildItem({ key: 'debug', label: 'Дебаг', routeName: 'Debug', icon: 'console' }),
]

const activeItems = (activeKey: string): NavItem[] =>
  NAV_ITEMS.map((item): NavItem => ({ ...item, active: item.key === activeKey }))

const lockedItems = (key: string, reason: string): NavItem[] =>
  NAV_ITEMS.map((item): NavItem => (item.key === key ? { ...item, isAvailable: false, reason } : item))

const mountSpine = (overrides: Partial<SpineProps> = {}) => {
  const pinia = createPinia()
  setActivePinia(pinia)
  const props = {
    items: NAV_ITEMS,
    project: PROJECT,
    projectVersion: PROJECT_VERSION,
    accountName: ACCOUNT_NAME,
    projectDisplay: 'tile' as const,
    ...overrides,
  }
  useAccountsStore().selectedUsername = props.accountName
  return mount(Spine, {
    props: props as never,
    global: { plugins: [pinia] },
  })
}

const rows = (wrapper: ReturnType<typeof mountSpine>): DOMWrapper<Element>[] => wrapper.findAll('.nav-row')

const rowLabels = (wrapper: ReturnType<typeof mountSpine>): string[] =>
  wrapper.findAll('.nav-row__label').map((label) => label.text())

const rowByLabel = (wrapper: ReturnType<typeof mountSpine>, label: string): DOMWrapper<Element> | undefined =>
  rows(wrapper).filter((row) => row.find('.nav-row__label').text() === label)[0]

const pressEnter = async (row: DOMWrapper<Element>): Promise<void> => {
  await row.trigger('keydown', { key: 'Enter' })
  await row.trigger('click')
}

const tooltipTexts = (wrapper: ReturnType<typeof mountSpine>): string[] =>
  wrapper.findAll('.tooltip__bubble').map((bubble) => bubble.text()).filter((text) => text !== '')

afterEach((): void => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('Spine structure', () => {
  it('TC-12: is a nav labelled Главная навигация, 240 wide on app-bg with a token sheet shadow', () => {
    const wrapper = mountSpine()
    const nav = wrapper.find('nav')

    expect(nav.exists()).toBe(true)
    expect(nav.attributes('aria-label')).toBe('Главная навигация')

    const style = styleSource()
    expect(style).toContain('width: var(--sidebar-width)')
    expect(style).toMatch(/background(?:-color)?:\s*var\(--app-bg\)/)
    expect(style).toMatch(/box-shadow:\s*calc\(var\(--space-16\)\s*\+\s*var\(--space-2\)\)/)

    wrapper.unmount()
  })

  it('TC-12: renders the model rows in order, Главная first and Дебаг last', () => {
    const wrapper = mountSpine()

    expect(rowLabels(wrapper)).toEqual([
      'Главная',
      'Моды',
      'Лаунчер',
      'Проект',
      'Игра',
      'Внешний вид',
      'Аккаунт',
      'Дебаг',
    ])

    wrapper.unmount()
  })

  it('TC-12: puts the Настройки group heading between Моды and the nested rows', () => {
    const wrapper = mountSpine()
    const html = wrapper.html()

    expect(wrapper.text()).toContain('Настройки')
    expect(html.indexOf('Моды')).toBeLessThan(html.indexOf('Настройки'))
    expect(html.indexOf('Настройки')).toBeLessThan(html.indexOf('Лаунчер'))

    wrapper.unmount()
  })

  it('TC-12: draws the group heading as its own element, not as a navigation item', () => {
    const wrapper = mountSpine()
    const heading = wrapper
      .findAll('h1, h2, h3, h4, h5, h6, div, span, p')
      .filter((element) => element.text() === 'Настройки')
      .find((element) => element.element.closest('.nav-row') === null)

    expect(heading).toBeDefined()
    expect(heading?.element.tagName).not.toBe('BUTTON')
    expect(heading?.attributes('aria-current')).toBeUndefined()
    expect(rowLabels(wrapper)).not.toContain('Настройки')

    wrapper.unmount()
  })

  it('TC-12: nests the five settings rows under the heading', () => {
    const wrapper = mountSpine()
    const nested = rows(wrapper).filter((row) => row.classes().includes('nav-row--nested'))

    expect(nested).toHaveLength(5)
    expect(nested.map((row) => row.find('.nav-row__label').text())).toEqual([
      'Лаунчер',
      'Проект',
      'Игра',
      'Внешний вид',
      'Аккаунт',
    ])

    wrapper.unmount()
  })

  it('TC-12: leaves Аккаунты and Добавить профиль out of the spine', () => {
    const wrapper = mountSpine()

    expect(rows(wrapper)).toHaveLength(NAV_ITEMS.filter((item) => item.kind !== 'label').length)
    expect(wrapper.text()).not.toContain('Аккаунты')
    expect(wrapper.text()).not.toContain('Добавить профиль')

    wrapper.unmount()
  })

  it('TC-12: renders exactly one row per item it receives', () => {
    const wrapper = mountSpine({ items: NAV_ITEMS.slice(0, 2) })

    expect(rows(wrapper)).toHaveLength(2)

    wrapper.unmount()
  })
})

describe('Spine rhythm and project block', () => {
  it('TC-13: keeps the generator top paddings and the tight row tokens', () => {
    const style = styleSource()

    expect(style).toContain('--spine-nav-padding-top: var(--space-20)')
    expect(style).toMatch(/&--tight\s*\{[\s\S]*?--spine-nav-padding-top: var\(--space-12\)/)
    expect(style).toContain('var(--nav-row-height)')
    expect(style).toContain('var(--nav-row-height-nested)')
    expect(style).toContain('var(--nav-row-height-tight)')
    expect(style).toContain('var(--nav-row-height-nested-tight)')
    expect(style).not.toMatch(/height:\s*(44|40|38|32)px/)
  })

  it('TC-13: declares the two tight tokens next to nav-row-height', () => {
    const colors = readSource(COLORS_PATH)

    expect(colors).toMatch(/--nav-row-height-tight:\s*40px/)
    expect(colors).toMatch(/--nav-row-height-nested-tight:\s*32px/)
  })

  it('TC-13: the nested step is the row height plus the 4px gap, no raw 42 or 36 step', () => {
    const style = styleSource()
    const nav = style.match(/&__nav\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(nav).toContain('gap: var(--space-4)')
    expect(style).not.toMatch(/\b(42|36)px\b/)
  })

  it('TC-13: Дебаг starts 18 (12 in the tight rhythm) after the last nested row', () => {
    const style = styleSource()
    const nav = style.match(/&__nav\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''
    const gap = Number(nav.match(/gap:\s*var\(--space-(\d+)\)/)?.[1] ?? 0)
    const afterNested = style.match(/--spine-after-nested-gap:\s*calc\(var\(--space-(\d+)\)\s*\+\s*var\(--space-(\d+)\)\)/)
    const afterNestedTight = style.match(/&--tight\s*\{[\s\S]*?--spine-after-nested-gap:\s*var\(--space-(\d+)\)/)

    expect(gap).toBe(4)
    expect(gap + Number(afterNested?.[1]) + Number(afterNested?.[2])).toBe(18)
    expect(gap + Number(afterNestedTight?.[1])).toBe(12)
    expect(style).toMatch(/&--after-nested\s*\{\s*margin-top:\s*var\(--spine-after-nested-gap\)/)
  })

  it('TC-13: the group heading sits at x 26 and is set as a strong heading, left aligned', () => {
    const style = styleSource()
    const heading = style.match(/&__group-title\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(heading).toContain('padding-left: calc(var(--space-24) + var(--space-2))')
    expect(heading).toContain('@include mixins.text(body-sm, muted, left)')
    expect(heading).toContain('font-weight: var(--weight-semibold)')
    expect(heading).toContain('height: var(--spine-group-title-height)')
  })

  it('TC-13: the key display turns on the tight rhythm, the tile display does not', () => {
    const tile = mountSpine({ projectDisplay: 'tile' })
    const key = mountSpine({ projectDisplay: 'key' })

    expect(tile.classes()).not.toContain('spine--tight')
    expect(key.classes()).toContain('spine--tight')

    tile.unmount()
    key.unmount()
  })

  it('TC-13: the tile layout shows the 216x136 project tile and hides the key', () => {
    const wrapper = mountSpine({ projectDisplay: 'tile' })
    const tile = wrapper.find('.spine__project-tile')

    expect(tile.exists()).toBe(true)
    expect(wrapper.find('.spine__project-key').exists()).toBe(false)
    expect(tile.text()).toContain(PROJECT)
    expect(tile.text()).toContain(PROJECT_VERSION)

    wrapper.unmount()
  })

  it('TC-13: the key layout shows the 216x56 project key and hides the tile', () => {
    const wrapper = mountSpine({ projectDisplay: 'key' })
    const key = wrapper.find('.spine__project-key')

    expect(key.exists()).toBe(true)
    expect(wrapper.find('.spine__project-tile').exists()).toBe(false)
    expect(key.text()).toContain(PROJECT)
    expect(key.text()).toContain(PROJECT_VERSION)

    wrapper.unmount()
  })

  it('TC-13: the styles carry the tile, key, inset, gap and footer offsets', () => {
    const style = styleSource()

    expect(style).toContain('var(--project-card-width)')
    expect(style).toContain('var(--project-card-height)')
    expect(style).toContain('--spine-project-tile-height: 136px')
    expect(style).toContain('--spine-project-gap: 30px')
    expect(style).toContain('margin: 0 var(--space-12) var(--spine-project-gap)')
  })

  it('TC-13: drops the native button border and highlights the whole tile accent ring while pressed', () => {
    const style = styleSource()
    const tile = style.match(/&__project-tile\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''
    const general = readSource('src/01-app/assets/general.scss')

    expect(general).toMatch(/button\s*\{[^}]*border:\s*none/)
    expect(tile).toMatch(/&:active\s*\{[^}]*var\(--ring-accent\)/s)
    expect(tile).not.toContain('outline: none')
  })

  it('TC-13: shows the default project cover on the tile and the key', () => {
    const tile = mountSpine({ projectDisplay: 'tile' })
    const tileCover = tile.find('.spine__project-tile .spine__project-cover')

    expect(tileCover.exists()).toBe(true)
    expect(tileCover.element.tagName).toBe('IMG')
    expect(tileCover.attributes('src')).toBeTruthy()
    expect(tileCover.attributes('alt')).toBe('')
    expect(tileCover.attributes('aria-hidden')).toBe('true')
    expect(tile.find('.spine__project-tile .spine__project-scrim').exists()).toBe(true)
    tile.unmount()

    const key = mountSpine({ projectDisplay: 'key' })
    const keyCover = key.find('.spine__project-key .spine__project-key-cover')

    expect(keyCover.exists()).toBe(true)
    expect(keyCover.element.tagName).toBe('IMG')
    expect(keyCover.attributes('src')).toBeTruthy()
    expect(keyCover.attributes('alt')).toBe('')
    expect(keyCover.attributes('aria-hidden')).toBe('true')
    expect(key.find('.spine__project-key .spine__project-key-icon').exists()).toBe(true)
    key.unmount()

    const style = styleSource()
    expect(style).toMatch(/&__project-cover\s*\{[\s\S]*?object-fit:\s*cover/)
    expect(style).toMatch(/&__project-key-cover\s*\{[\s\S]*?object-fit:\s*cover/)
    expect(style).toMatch(/&__project-scrim\s*\{[\s\S]*?var\(--project-cover-scrim\)/)
  })

  it('TC-13: the tile and the key are buttons named after the project', () => {
    const tile = mountSpine({ projectDisplay: 'tile' }).find('.spine__project-tile')
    const key = mountSpine({ projectDisplay: 'key' }).find('.spine__project-key')

    expect(tile.exists()).toBe(true)
    expect(tile.element.tagName).toBe('BUTTON')
    expect(tile.attributes('aria-label')).toContain(PROJECT)
    expect(key.exists()).toBe(true)
    expect(key.element.tagName).toBe('BUTTON')
    expect(key.attributes('aria-label')).toContain(PROJECT)
  })
})

describe('Spine active row', () => {
  it('TC-14: marks exactly the active row with aria-current page and the active modifier', () => {
    const wrapper = mountSpine({ items: activeItems('home') })
    const active = wrapper.findAll('.nav-row--active')

    expect(active).toHaveLength(1)
    expect(active[0]?.attributes('aria-current')).toBe('page')
    expect(active[0]?.find('.nav-row__label').text()).toBe('Главная')

    wrapper.unmount()
  })

  it('TC-14: an active nested row is the only active row', () => {
    const wrapper = mountSpine({ items: activeItems('appearance') })
    const active = wrapper.findAll('.nav-row--active')

    expect(active).toHaveLength(1)
    expect(active[0]?.find('.nav-row__label').text()).toBe('Внешний вид')
    expect(active[0]?.attributes('aria-current')).toBe('page')

    wrapper.unmount()
  })

  it('TC-14: inactive rows carry neither aria-current nor the active modifier', () => {
    const wrapper = mountSpine({ items: activeItems('mods') })
    const inactive = rows(wrapper).filter((row) => !row.classes().includes('nav-row--active'))

    expect(inactive.length).toBeGreaterThan(0)
    for (const row of inactive) {
      expect(row.attributes('aria-current')).toBeUndefined()
    }

    wrapper.unmount()
  })

  it('TC-14: builds the sheet backdrop from the spine tab, fillet and line mixins', () => {
    const mixins = readSource(MIXINS_PATH)
    const style = styleSource()

    expect(mixins).toMatch(/@mixin nav-spine-tab/)
    expect(mixins).toMatch(/@mixin nav-fillet-side/)
    expect(mixins).toMatch(/@mixin nav-spine-line/)
    expect(style).toContain('nav-spine-tab')
    expect(style).toContain('nav-fillet-side')
    expect(style).toContain('nav-spine-line')
    expect(style).toContain('var(--login-bg-form)')
  })

  it('TC-14: draws the two 8x8 fillets only on the active row', () => {
    const active = mountSpine({ items: activeItems('home') })
    const idle = mountSpine()

    expect(active.findAll('.spine__active-fillet')).toHaveLength(2)
    expect(active.findAll('.spine__active-fillet--top')).toHaveLength(1)
    expect(active.findAll('.spine__active-fillet--bottom')).toHaveLength(1)
    expect(idle.findAll('.spine__active-fillet')).toHaveLength(0)

    active.unmount()
    idle.unmount()
  })

  it('TC-14: glues the active backdrop to the sheet edge, 14 for a main row and 26 for a nested one', () => {
    const style = styleSource()

    expect(style).toMatch(/&--active::before\s*\{[\s\S]*?inset:\s*0 0 0 14px/)
    expect(style).toMatch(/&--nested\.spine__row--active::before\s*\{[\s\S]*?inset:\s*0 0 0 26px/)
    expect(style).toMatch(/nav-spine-tab\(10px/)
    expect(style).toMatch(/nav-spine-tab\(8px/)
  })

  it('TC-14: interrupts the sheet edge line under the active row', () => {
    const wrapper = mountSpine({ items: activeItems('home') })
    const activeRow = wrapper.find('.spine__row--active')
    const style = styleSource()

    expect(activeRow.exists()).toBe(true)
    expect(style).toMatch(/\.spine::after|&::after\s*\{[\s\S]*?background:\s*var\(--border-strong\)/)
    expect(style).toMatch(/&__row\s*\{[\s\S]*?z-index:\s*1/)
    expect(style).toMatch(/&--active::before\s*\{[\s\S]*?z-index:\s*-1/)
    expect(style).toMatch(/&--active::before\s*\{[\s\S]*?inset:\s*0 0 0 14px/)

    wrapper.unmount()
  })
})

describe('Spine locked rows', () => {
  it('TC-15: a locked row shows its reason, aria-disabled and stays out of tab order', () => {
    const wrapper = mountSpine({ items: lockedItems('project', 'Требуется авторизация') })
    const locked = rows(wrapper).filter((row) => row.attributes('aria-disabled') === 'true')

    expect(locked).toHaveLength(1)
    expect(locked[0]?.find('.nav-row__label').text()).toBe('Проект')
    expect(locked[0]?.attributes('tabindex')).toBe('-1')
    expect(locked[0]?.attributes('aria-label')).toContain('Требуется авторизация')
    expect(tooltipTexts(wrapper)).toEqual([])

    wrapper.unmount()
  })

  it('TC-15: does not render tooltips for locked rows on focus or hover', async () => {
    const wrapper = mountSpine({ items: lockedItems('project', 'Требуется авторизация') })
    const [locked] = rows(wrapper).filter((row) => row.attributes('aria-disabled') === 'true')

    expect(locked).toBeDefined()
    if (!locked) return
    await locked.trigger('focusin')
    await locked.trigger('mouseenter')
    await nextTick()

    expect(wrapper.find('.tooltip').exists()).toBe(false)
    expect(wrapper.find('.tooltip__bubble').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-15: a row locked for another reason carries that reason verbatim', () => {
    const reasons = [
      'Проект ещё не инициализирован',
      'Недоступно в офлайн-режиме',
      'Не удалось загрузить настройки проекта',
    ]

    for (const reason of reasons) {
      const wrapper = mountSpine({ items: lockedItems('launcher', reason) })
      const locked = rows(wrapper).filter((row) => row.attributes('aria-disabled') === 'true')

      expect(locked).toHaveLength(1)
      expect(locked[0]?.attributes('aria-label')).toContain(reason)
      expect(tooltipTexts(wrapper)).toEqual([])

      wrapper.unmount()
    }
  })

  it('TC-15: a locked row selects neither on click nor on Enter, an available row does', async () => {
    const wrapper = mountSpine({ items: lockedItems('project', 'Требуется авторизация') })
    const [locked] = rows(wrapper).filter((row) => row.attributes('aria-disabled') === 'true')
    const available = rowByLabel(wrapper, 'Главная')

    expect(locked).toBeDefined()
    expect(available).toBeDefined()
    if (!locked || !available) return
    await locked.trigger('click')
    await pressEnter(locked)
    expect(wrapper.emitted('select')).toBeUndefined()

    await pressEnter(available)
    expect(wrapper.emitted('select')).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-15: an available row has no lock attributes and no reason', () => {
    const wrapper = mountSpine()

    expect(rows(wrapper).length).toBeGreaterThan(0)
    for (const row of rows(wrapper)) {
      expect(row.attributes('aria-disabled')).toBeUndefined()
      expect(row.attributes('aria-label')).toBeUndefined()
    }
    expect(tooltipTexts(wrapper)).toEqual([])

    wrapper.unmount()
  })
})

describe('Spine account footer', () => {
  it('TC-16: shows the active account with identicon and name without the licensed caption', () => {
    const wrapper = mountSpine()
    const footer = wrapper.find('.spine__account')

    expect(footer.exists()).toBe(true)
    expect(footer.element.tagName).toBe('BUTTON')
    expect(footer.find('img.identicon').attributes('src')).toBe('data:image/png;base64,Tekina')
    expect(footer.text()).toContain('Tekina')
    expect(footer.text()).not.toContain('Лицензионный аккаунт')
    expect(footer.find('.spine__account-caption').exists()).toBe(false)
    expect(footer.attributes('aria-label')).toBe('Tekina')

    wrapper.unmount()
  })

  it('TC-16: emits open-account with the footer rect on click', async () => {
    const wrapper = mountSpine()
    const footer = wrapper.find('.spine__account')
    const rect = {
      x: 0,
      y: 544,
      width: 216,
      height: 56,
      top: 544,
      left: 12,
      right: 228,
      bottom: 600,
      toJSON: (): Record<string, number> => ({ width: 216, height: 56 }),
    } as DOMRect
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(rect)

    await footer.trigger('click')

    const events = wrapper.emitted('open-account')
    expect(events).toHaveLength(1)
    expect(events?.[0]?.[0]).toMatchObject({ width: 216, height: 56 })

    wrapper.unmount()
  })

  it('TC-16: the footer sits 16 from the bottom with the tile 30 and the key 12 above it', () => {
    const style = styleSource()
    const shared = style.match(/&__project-key,\s*&__account\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''
    const project = style.match(/&__project\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(style).toMatch(/padding-bottom:\s*var\(--space-16\)/)
    expect(shared).toContain('height: var(--project-card-height)')
    expect(shared).toContain('width: var(--project-card-width)')
    expect(project).toContain('margin: 0 var(--space-12) var(--spine-project-gap)')
    expect(style).toMatch(/&--key\s*\{[\s\S]*?margin-bottom:\s*var\(--space-12\)/)
  })

  it('TC-16: the footer swaps its icon between a logged-in account and the empty state', () => {
    const loggedIn = mountSpine()
    const empty = mountSpine({ accountName: '' })
    const loggedInIcon = loggedIn.find('.spine__account-icon')
    const emptyIcon = empty.find('.spine__account-icon')

    expect(loggedInIcon.exists()).toBe(true)
    expect(emptyIcon.exists()).toBe(true)
    expect(loggedInIcon.attributes('data-icon')).toBe('swap')
    expect(emptyIcon.attributes('data-icon')).toBe('chevron')
    expect(empty.find('.spine__account-cap').exists()).toBe(true)
    expect(empty.find('.spine__account-cap .icon-stub').attributes('data-icon')).toBe('person')

    loggedIn.unmount()
    empty.unmount()
  })

  it('TC-16: centers a larger account switch icon vertically in the footer', () => {
    const style = styleSource()
    const icon = style.match(/&__account-icon\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(icon).toContain('width: var(--icon-size-lg)')
    expect(icon).toContain('height: var(--icon-size-lg)')
    expect(icon).toContain('top: 50%')
    expect(icon).toContain('transform: translateY(-50%)')
    expect(icon).toContain('right: var(--space-12)')
  })

  it('TC-16: draws the footer as a surface-card at 12 radius with a border-subtle and the identicon square at 8', () => {
    const style = styleSource()
    const shared = style.match(/&__project-key,\s*&__account\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(shared).toContain('background: var(--surface-card)')
    expect(shared).toContain('border: 1px solid var(--border-subtle)')
    expect(shared).toContain('border-radius: var(--radius-card-lg)')
    expect(shared).toContain('box-shadow: var(--elevation-card)')
    expect(style).toContain('@include mixins.box(var(--avatar-size-sm), var(--radius-card), false)')
  })

  it('TC-16: the tile and the key emit open-project on click', async () => {
    for (const projectDisplay of ['tile', 'key'] as const) {
      const wrapper = mountSpine({ projectDisplay })

      await wrapper.find(`.spine__project-${projectDisplay}`).trigger('click')

      expect(wrapper.emitted('open-project')).toHaveLength(1)
      wrapper.unmount()
    }
  })
})

describe('Spine empty states', () => {
  it('TC-43: an empty project list hides the tile and the key but keeps the navigation', () => {
    for (const projectDisplay of ['tile', 'key'] as const) {
      const wrapper = mountSpine({ project: '', projectVersion: '', projectDisplay })

      expect(wrapper.find('.spine__project-tile').exists()).toBe(false)
      expect(wrapper.find('.spine__project-key').exists()).toBe(false)
      expect(rows(wrapper).length).toBeGreaterThan(0)

      wrapper.unmount()
    }
  })

  it('TC-45: no account shows the empty footer without identicon and name', () => {
    const wrapper = mountSpine({ accountName: '' })
    const footer = wrapper.find('.spine__account')

    expect(footer.exists()).toBe(true)
    expect(footer.text()).toContain('Нет активного аккаунта')
    expect(footer.find('img.identicon').exists()).toBe(false)
    expect(footer.text()).not.toContain('Лицензионный аккаунт')
    expect(footer.attributes('aria-label')).toBe('Нет активного аккаунта')

    wrapper.unmount()
  })
})

describe('Spine mods numeric badge (TC-17)', () => {
  it('TC-17: draws the number on Моды when there are updates to install', () => {
    const wrapper = mountSpine()
    const mods = rowByLabel(wrapper, 'Моды')
    const badge = mods?.find('.nav-row__badge')

    expect(mods).toBeDefined()
    expect(badge?.exists()).toBe(true)
    expect(badge?.text()).toBe('2')

    wrapper.unmount()
  })

  it('TC-17: passes any positive count through to the row', () => {
    const items = NAV_ITEMS.map((item) => (item.key === 'mods' ? { ...item, badgeCount: 12 } : item))
    const wrapper = mountSpine({ items })
    const badge = rowByLabel(wrapper, 'Моды')?.find('.nav-row__badge')

    expect(badge?.exists()).toBe(true)
    expect(badge?.text()).toBe('12')

    wrapper.unmount()
  })

  it('TC-17: draws no badge when nothing is available to update', () => {
    const items = NAV_ITEMS.map((item) => (item.key === 'mods' ? { ...item, badgeCount: 0 } : item))
    const wrapper = mountSpine({ items })
    const mods = rowByLabel(wrapper, 'Моды')

    expect(mods?.find('.nav-row__badge').exists()).toBe(false)
    expect(mods?.text()).not.toMatch(/\d/)

    wrapper.unmount()
  })
})

describe('Spine events', () => {
  it('select carries the routeName of the clicked row', async () => {
    const wrapper = mountSpine()
    const mods = rowByLabel(wrapper, 'Моды')

    await mods?.trigger('click')

    expect(wrapper.emitted('select')?.[0]).toEqual(['Mods'])

    wrapper.unmount()
  })
})
