import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import { Icon, type IconType } from '@/06-shared'
import BottomBar from '../BottomBar.vue'

interface TabItem {
  key: string
  label: string
  icon: IconType
  active: boolean
  badgeCount: number
}

interface SettingsItem {
  key: string
  label: string
  routeName: string
  isAvailable: boolean
  reason: string
  active?: boolean
}

interface BarProps {
  items: TabItem[]
  settingsItems: SettingsItem[]
  labels: boolean
  menuOpen: boolean
}

const BOTTOM_BAR_PATH = 'src/03-widgets/frame/BottomBar.vue'
const MIXINS_PATH = 'src/01-app/assets/mixins.scss'

const bottomBarSource = readFileSync(join(process.cwd(), BOTTOM_BAR_PATH), 'utf-8')
const mixinsSource = readFileSync(join(process.cwd(), MIXINS_PATH), 'utf-8')

const styleSource = (): string => bottomBarSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const ruleBlock = (selector: string): string => {
  const style = styleSource()
  const start = style.indexOf(selector)
  if (start < 0) return ''
  const open = style.indexOf('{', start)
  let depth = 0
  for (let index = open; index < style.length; index += 1) {
    if (style[index] === '{') depth += 1
    if (style[index] !== '}') continue
    depth -= 1
    if (depth === 0) return style.slice(open + 1, index)
  }
  return ''
}

const items: TabItem[] = [
  { key: 'accounts', label: 'Главная', icon: 'home', active: true, badgeCount: 0 },
  { key: 'mods', label: 'Моды', icon: 'puzzle', active: false, badgeCount: 2 },
  { key: 'settings', label: 'Настройки', icon: 'settings', active: false, badgeCount: 0 },
  { key: 'debug', label: 'Дебаг', icon: 'console', active: false, badgeCount: 0 },
]

const settingsItems: SettingsItem[] = [
  { key: 'launcher', label: 'Лаунчер', routeName: 'SettingsLauncher', isAvailable: true, reason: '' },
  { key: 'project', label: 'Проект', routeName: 'SettingsProject', isAvailable: false, reason: 'Проект ещё не инициализирован' },
  { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: true, reason: '' },
  { key: 'skin', label: 'Внешний вид', routeName: 'SettingsSkin', isAvailable: false, reason: 'Требуется авторизация' },
  { key: 'account', label: 'Аккаунт', routeName: 'SettingsAccount', isAvailable: true, reason: '' },
]

const mountBar = (overrides: Partial<BarProps> = {}) =>
  mount(BottomBar, {
    attachTo: document.body,
    props: { items, settingsItems, labels: true, menuOpen: false, ...overrides } as never,
  })

const tabs = (wrapper: ReturnType<typeof mountBar>) => wrapper.findAll('.bottom-bar__tab')

const menuRows = (wrapper: ReturnType<typeof mountBar>) => wrapper.findAll('.bottom-bar__menu-row')

afterEach((): void => {
  document.body.innerHTML = ''
})

describe('BottomBar composition (TC-18)', () => {
  it('TC-18: roots the panel in a nav labelled Главная навигация', () => {
    const bar = mountBar()

    expect(bar.element.tagName).toBe('NAV')
    expect(bar.attributes('aria-label')).toBe('Главная навигация')
  })

  it('TC-18: shows the four tabs in the order Главная, Моды, Настройки, Дебаг', () => {
    const labels = tabs(mountBar()).map((tab) => tab.find('.nav-row__label').text())

    expect(labels).toEqual(['Главная', 'Моды', 'Настройки', 'Дебаг'])
  })

  it('TC-18: marks only the active tab with aria-current page', () => {
    const current = tabs(mountBar()).map((tab) => tab.attributes('aria-current'))

    expect(current).toEqual(['page', undefined, undefined, undefined])
  })

  it('TC-18: emits select with the tab key on click', async () => {
    const bar = mountBar()

    await tabs(bar)[1]?.trigger('click')

    expect(bar.emitted('select')).toEqual([['mods']])
  })

  it('TC-18: closes the settings menu when another tab is selected', async () => {
    const bar = mountBar({ menuOpen: true })

    await tabs(bar)[1]?.trigger('click')

    expect(bar.emitted('toggle-menu')).toEqual([[false]])
    expect(bar.emitted('select')).toEqual([['mods']])
  })

  it('TC-18: shows the generator icons home, puzzle, settings and console on the four tabs', () => {
    const icons = tabs(mountBar()).map((tab) => tab.findComponent(Icon).props('type'))

    expect(icons).toEqual(['home', 'puzzle', 'settings', 'console'])
  })

  it('TC-18: gives the settings tab aria-haspopup menu and aria-expanded from menuOpen', () => {
    const [, , closed] = tabs(mountBar())
    const [, , opened] = tabs(mountBar({ menuOpen: true }))

    expect(closed?.attributes('aria-haspopup')).toBe('menu')
    expect(closed?.attributes('aria-expanded')).toBe('false')
    expect(opened?.attributes('aria-expanded')).toBe('true')
  })

  it('TC-18: toggles the settings menu on the settings tab', async () => {
    const closed = mountBar()
    const opened = mountBar({ menuOpen: true })

    await tabs(closed)[2]?.trigger('click')
    await tabs(opened)[2]?.trigger('click')

    expect(Object.values(closed.emitted()).flat()).toContainEqual([true])
    expect(Object.values(opened.emitted()).flat()).toContainEqual([false])
  })

  it('TC-18: paints the panel app-bg with the border-subtle top line', () => {
    const style = styleSource()

    expect(style).toContain('var(--app-bg)')
    expect(style).toContain('var(--border-subtle)')
  })

  it('TC-18: draws the active tab from the panel top with the 12 top radius', () => {
    expect(styleSource()).toContain('var(--login-bg-form)')
    expect(`${styleSource()} ${mixinsSource}`).toMatch(
      /border-radius:\s*(var\(--radius-card-lg\)|12px)\s+(var\(--radius-card-lg\)|12px)\s+0\s+0/,
    )
  })

  it('TC-18: consumes the nav-bar-tab, nav-fillet-bottom and nav-bar-line mixins', () => {
    const style = styleSource()

    expect(mixinsSource).toMatch(/@mixin nav-bar-tab\b/)
    expect(mixinsSource).toMatch(/@mixin nav-fillet-bottom\b/)
    expect(mixinsSource).toMatch(/@mixin nav-bar-line\b/)
    expect(style).toMatch(/@include\s+mixins\.nav-bar-tab/)
    expect(style).toMatch(/@include\s+mixins\.nav-fillet-bottom/)
    expect(style).toMatch(/@include\s+mixins\.nav-bar-line/)
  })

  it('TC-18: breaks the top line under the active tab by stacking the active tab above it', () => {
    const line = ruleBlock('&::before')
    const active = ruleBlock('&__tab--active.nav-row')

    expect(line.length).toBeGreaterThan(0)
    expect(line).toMatch(/background:\s*var\(--border-subtle\)|var\(--border-subtle\)/)
    expect(active).toMatch(/z-index:\s*[1-9]/)
    expect(line).not.toMatch(/z-index:\s*[1-9]/)
  })

  it('TC-18: draws the tab as a NavRow column with the 32 capsule and the 18 icon', () => {
    const [tab] = tabs(mountBar())
    const navRowSource = readFileSync(join(process.cwd(), 'src/06-shared/components/NavRow.vue'), 'utf-8')

    expect(tab?.classes()).toContain('nav-row')
    expect(tab?.classes()).toContain('nav-row--column')
    expect(tab?.find('.nav-row__cap').exists()).toBe(true)
    expect(tab?.findComponent(Icon).props('type')).toBe('home')
    expect(navRowSource).toContain('var(--nav-cap-size)')
    expect(navRowSource).toContain('var(--icon-size)')
  })
})

describe('BottomBar label modes (TC-19)', () => {
  it('TC-19: shows labels by default', () => {
    const labels = mountBar()
      .findAll('.bottom-bar__tab .nav-row__label')
      .map((label) => label.text())

    expect(labels).toEqual(['Главная', 'Моды', 'Настройки', 'Дебаг'])
  })

  it('TC-19: hides labels when labels is false', () => {
    const wrapper = mountBar({ labels: false })
    const labels = wrapper.findAll('.bottom-bar__tab .nav-row__label').map((label) => label.text())

    expect(labels).toEqual(['', '', '', ''])
    expect(styleSource()).toMatch(/\.nav-row__label:empty\s*\{\s*display:\s*none/)
  })

  it('TC-19: keeps an accessible name on every icon-only tab', () => {
    const wrapper = mountBar({ labels: false })
    const names = tabs(wrapper).map((tab) => tab.attributes('aria-label') ?? tab.text())

    expect(names).toEqual(['Главная', 'Моды', 'Настройки', 'Дебаг'])
  })

  it('TC-19: declares the 64 and 52 heights and the 132 and 84 widths', () => {
    const style = styleSource()

    expect(style).toContain('64px')
    expect(style).toContain('52px')
    expect(style).toContain('132px')
    expect(style).toContain('84px')
  })

  it('TC-19: never shrinks a tab below 84', () => {
    expect(styleSource()).toMatch(/min-width:\s*84px/)
  })

  it('TC-19: centers the tab group with the 4 step', () => {
    const style = styleSource()

    expect(style).toMatch(/justify-content:\s*center/)
    expect(style).toMatch(/gap:\s*var\(--space-4\)/)
  })
})

describe('BottomBar settings menu (TC-20)', () => {
  it('TC-20: renders no menu while menuOpen is false', () => {
    expect(mountBar().find('.bottom-bar__menu').exists()).toBe(false)
  })

  it('TC-20: renders the menu with role menu and one menuitem per settings section in order', () => {
    const bar = mountBar({ menuOpen: true })
    const menu = bar.find('.bottom-bar__menu')

    expect(menu.exists()).toBe(true)
    expect(menu.attributes('role')).toBe('menu')
    expect(menuRows(bar).map((row) => row.find('.bottom-bar__menu-label').text())).toEqual([
      'Лаунчер',
      'Проект',
      'Игра',
      'Внешний вид',
      'Аккаунт',
    ])
    expect(menuRows(bar).map((row) => row.attributes('role'))).toEqual([
      'menuitem',
      'menuitem',
      'menuitem',
      'menuitem',
      'menuitem',
    ])
  })

  it('TC-20: places the menu 8 above the panel at 228 wide with 44 rows', () => {
    const style = styleSource()

    expect(style).toContain('228px')
    expect(style).toMatch(/margin-bottom:\s*var\(--space-8\)|bottom:\s*calc\(100%\s*\+\s*var\(--space-8\)\)/)
    expect(style).toMatch(/height:\s*(44px|var\(--nav-row-height\))/)
  })

  it('TC-20: starts the menu 10 left of the settings tab', () => {
    expect(styleSource()).toMatch(/-\s*10px/)
  })

  it('TC-20: fills the selected section with accent-active-bg and a 6 radius', () => {
    const style = styleSource()

    expect(style).toContain('var(--accent-active-bg)')
    expect(style).toMatch(/border-radius:\s*(6px|var\(--radius-(badge|input)\))/)
  })

  it('TC-20: marks the active section row with the selected modifier and aria-current', () => {
    const withActive = settingsItems.map((item) =>
      item.key === 'launcher' ? { ...item, active: true } : item,
    )
    const bar = mountBar({ menuOpen: true, settingsItems: withActive })
    const rows = menuRows(bar)

    expect(rows[0]?.classes()).toContain('bottom-bar__menu-row--selected')
    expect(rows[0]?.attributes('aria-current')).toBe('page')
    expect(rows[1]?.classes()).not.toContain('bottom-bar__menu-row--selected')
    expect(rows[1]?.attributes('aria-current')).toBeUndefined()
  })

  it('TC-20: labels the settings menu for screen readers as Меню настроек', () => {
    const bar = mountBar({ menuOpen: true })

    expect(bar.find('.bottom-bar__menu').attributes('aria-label')).toBe('Меню настроек')
  })

  it('TC-20: draws a 32 capsule and the label at 56 inside the rows', () => {
    const style = styleSource()

    expect(style).toContain('var(--nav-cap-size)')
    expect(style).toContain('56px')
  })

  it('TC-20: draws a section icon in every row capsule and highlights the selected capsule', () => {
    const withActive = settingsItems.map((item) =>
      item.key === 'launcher' ? { ...item, active: true } : item,
    )
    const bar = mountBar({ menuOpen: true, settingsItems: withActive })
    const glyphs = menuRows(bar).map((row) => row.find('.bottom-bar__menu-cap svg').attributes('data-icon'))
    const style = styleSource()

    expect(glyphs).toEqual(['rocket', 'folder', 'gamepad', 'shirt', 'person'])
    expect(style).toMatch(/&--selected[\s\S]*?\.bottom-bar__menu-cap[\s\S]*?var\(--login-accent\)/)
    expect(style).toContain('var(--accent-icon-fill)')
  })

  it('TC-20: emits select-settings with the route name of an available row', async () => {
    const bar = mountBar({ menuOpen: true })

    await menuRows(bar)[0]?.trigger('click')

    expect(bar.emitted('select-settings')).toEqual([['SettingsLauncher']])
  })

  it('TC-20: gives a selected row no tabindex -1, only the blocked row leaves the tab order', () => {
    const withActive = settingsItems.map((item) =>
      item.key === 'launcher' ? { ...item, active: true } : item,
    )
    const rows = menuRows(mountBar({ menuOpen: true, settingsItems: withActive }))

    expect(rows[0]?.attributes('tabindex')).toBeUndefined()
    expect(rows[1]?.attributes('tabindex')).toBe('-1')
  })

  it('TC-20: shows a blocked row with its reason, aria-disabled and no selection', async () => {
    const bar = mountBar({ menuOpen: true })
    const [available, blocked] = menuRows(bar)

    expect(blocked?.attributes('aria-disabled')).toBe('true')
    expect(blocked?.attributes('tabindex')).toBe('-1')
    expect(blocked?.find('.tooltip__bubble').text()).toBe('Проект ещё не инициализирован')
    expect(available?.attributes('aria-disabled')).toBeUndefined()

    await blocked?.trigger('click')

    expect(bar.emitted('select-settings')).toBeUndefined()
  })

  it('TC-20: Escape closes the menu and returns focus to the settings tab', async () => {
    const bar = mountBar({ menuOpen: true })
    const [row] = menuRows(bar)

    if (!row) throw new Error('Строка меню настроек не найдена')
    ;(row.element as HTMLElement).focus()
    row.element.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    await nextTick()

    expect(Object.values(bar.emitted()).flat()).toContainEqual([false])
    await nextTick()

    expect(document.activeElement).toBe(tabs(bar)[2]?.element)
  })

  it('TC-20: focuses the first available section when the menu opens', async () => {
    const blockedFirst = settingsItems.map((item) => ({
      ...item,
      isAvailable: item.key !== 'launcher',
      reason: item.key === 'launcher' ? 'Требуется авторизация' : '',
    }))
    mountBar({ menuOpen: true, settingsItems: blockedFirst })
    await nextTick()

    expect(document.activeElement?.textContent).toContain('Проект')
  })

  it('TC-20: a click outside the panel closes the menu', async () => {
    const bar = mountBar({ menuOpen: true })

    document.body.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await nextTick()

    expect(Object.values(bar.emitted()).flat()).toContainEqual([false])
  })
})

describe('BottomBar Mods badge (TC-17)', () => {
  it.each([true, false])('TC-17: draws the update count at Моды when labels is %s', (labels) => {
    const bar = mountBar({ labels })
    const [, mods] = tabs(bar)
    const badge = mods?.find('.nav-row__badge')

    expect(mods?.exists()).toBe(true)
    expect(badge?.exists()).toBe(true)
    expect(badge?.text()).toBe('2')
  })

  it('TC-17: draws no badge at Моды when there is nothing to update', () => {
    const withoutBadge = items.map((item) =>
      item.key === 'mods' ? { ...item, badgeCount: 0 } : item,
    )
    const bar = mountBar({ items: withoutBadge })

    expect(tabs(bar)[1]?.find('.nav-row__badge').exists()).toBe(false)
    expect(tabs(bar)[1]?.text()).not.toMatch(/\d/)
  })

  it('TC-17: renders the count passed for Моды', () => {
    const withMore = items.map((item) =>
      item.key === 'mods' ? { ...item, badgeCount: 12 } : item,
    )
    const bar = mountBar({ items: withMore })
    const badge = tabs(bar)[1]?.find('.nav-row__badge')

    expect(badge?.exists()).toBe(true)
    expect(badge?.text()).toBe('12')
  })
})
