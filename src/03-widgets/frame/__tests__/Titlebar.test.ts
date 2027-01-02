import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import type { UnlistenFn } from '@/06-shared/api'

import { useAccountsStore, useCoreStore } from '@/05-entities'
import type { SessionInfo } from '@/06-shared'
import ThemeModeToggle from '@/03-widgets/theme/ThemeModeToggle.vue'
import { stubMatchMedia, stubOffsetParent } from '@/test-support/dom'
import Titlebar from '../Titlebar.vue'
import { setProjectScope } from '@/test-support/projectScope'

const unlisten = vi.hoisted(() => vi.fn())

const windowApi = vi.hoisted(() => ({
  minimizeWindow: vi.fn<() => Promise<void>>(),
  toggleMaximizeWindow: vi.fn<() => Promise<void>>(),
  closeWindow: vi.fn<() => Promise<void>>(),
  isWindowMaximized: vi.fn<() => Promise<boolean>>(),
  onWindowResized: vi.fn<(callback: () => void) => Promise<UnlistenFn>>(),
}))

const forbiddenApi = vi.hoisted(() => ({
  hideMainWindow: vi.fn<() => Promise<void>>(),
  exitLauncher: vi.fn<() => Promise<void>>(),
}))

const reportError = vi.hoisted(() => vi.fn())

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  ...windowApi,
  ...forbiddenApi,
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  ...windowApi,
  ...forbiddenApi,
  reportError,
}))

const SESSION: SessionInfo = { uuid: '069a79f4-44e9-4726-a5be-fca90e38aaf5', username: 'Tekina' }

const RECT = {
  x: 12,
  y: 8,
  width: 100,
  height: 28,
  top: 8,
  right: 112,
  bottom: 36,
  left: 12,
  toJSON: (): Record<string, never> => ({}),
} as DOMRect

const componentPath = join(process.cwd(), 'src/03-widgets/frame/Titlebar.vue')

const titlebarSource = (): string => readFileSync(componentPath, 'utf-8')

const titlebarStyle = (): string => {
  const source = titlebarSource()
  const start = source.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в Titlebar.vue')
  return source.slice(start)
}

const tokenSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenNumber = (name: string): number => {
  const match = tokenSource.match(new RegExp(`${name}:\\s*(\\d+)px`))
  if (!match) throw new Error(`Токен ${name} не найден в colors.scss`)
  return Number(match[1])
}

let pinia: Pinia
let resizeCallback: (() => void) | undefined

let restoreOffsetParent: () => void = () => {}
const originalRect = HTMLElement.prototype.getBoundingClientRect

beforeAll((): void => {
  restoreOffsetParent = stubOffsetParent()
  HTMLElement.prototype.getBoundingClientRect = (): DOMRect => RECT
  stubMatchMedia()
})

afterAll((): void => {
  HTMLElement.prototype.getBoundingClientRect = originalRect
  restoreOffsetParent()
  vi.unstubAllGlobals()
})

beforeEach((): void => {
  pinia = createPinia()
  setActivePinia(pinia)
  resizeCallback = undefined

  windowApi.minimizeWindow.mockReset().mockResolvedValue(undefined)
  windowApi.toggleMaximizeWindow.mockReset().mockResolvedValue(undefined)
  windowApi.closeWindow.mockReset().mockResolvedValue(undefined)
  windowApi.isWindowMaximized.mockReset().mockResolvedValue(false)
  windowApi.onWindowResized.mockReset().mockImplementation(async (callback: () => void) => {
    resizeCallback = callback
    return unlisten
  })
  forbiddenApi.hideMainWindow.mockReset().mockResolvedValue(undefined)
  forbiddenApi.exitLauncher.mockReset().mockResolvedValue(undefined)
  reportError.mockReset()
})

const mountTitlebar = (view: 'spine' | 'bottom' = 'bottom', labels = true) =>
  mount(Titlebar, {
    props: { view, labels },
    global: { plugins: [pinia] },
  })

const seedProjects = (): void => {
  const coreStore = useCoreStore()
  setProjectScope(coreStore, 'Cordelia', ['Cordelia', 'Sunhaven'])
  coreStore.version = '0.6.4'
}

const seedAccount = (): void => {
  const accountsStore = useAccountsStore()
  accountsStore.setLogins('Cordelia', ['Tekina'])
  accountsStore.session = SESSION
}

const maximizeButton = (wrapper: ReturnType<typeof mountTitlebar>) =>
  wrapper.find('button[aria-label="Развернуть окно"]')

const restoreButton = (wrapper: ReturnType<typeof mountTitlebar>) =>
  wrapper.find('button[aria-label="Восстановить окно"]')

describe('Titlebar composition (TC-5)', () => {
  it('renders the bar as a header without its own navigation role', () => {
    const wrapper = mountTitlebar()
    const header = wrapper.find('header.titlebar')

    expect(header.exists()).toBe(true)
    expect(header.attributes('role')).toBeUndefined()

    wrapper.unmount()
  })

  it('shows the launcher sign from public/icon.svg, the caption and the store version', () => {
    seedProjects()
    const wrapper = mountTitlebar()
    const sign = wrapper.find('img')

    expect(sign.exists()).toBe(true)
    expect(sign.attributes('src')).not.toBe('')
    expect(sign.attributes('aria-hidden')).toBe('true')
    expect(titlebarSource()).toContain('icon.svg')
    expect(wrapper.text()).toContain('Limacina')
    expect(wrapper.text()).toContain('0.6.4')

    wrapper.unmount()
  })

  it('draws the caption at body 14 in login-text-secondary like the sheet 06 frame', () => {
    const style = titlebarStyle()
    const caption = style.match(/&__caption\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(caption).toContain('@include mixins.text(body-sm, secondary)')
  })

  it('reuses ThemeModeToggle in the icons variant with two segments', () => {
    const wrapper = mountTitlebar()
    const toggle = wrapper.findComponent(ThemeModeToggle)

    expect(toggle.exists()).toBe(true)
    expect(toggle.props('variant')).toBe('icons')
    expect(wrapper.findAll('.theme-mode-toggle .segmented__item')).toHaveLength(2)

    wrapper.unmount()
  })

  it('keeps the mode switch a group with aria-pressed on each round button', () => {
    const wrapper = mountTitlebar()
    const group = wrapper.find('.theme-mode-toggle')
    const segments = wrapper.findAll('.theme-mode-toggle .segmented__item')

    expect(group.attributes('role')).toBe('group')
    expect(segments).toHaveLength(2)
    for (const segment of segments) {
      expect(['true', 'false']).toContain(segment.attributes('aria-pressed'))
    }
    expect(segments.filter((segment) => segment.attributes('aria-pressed') === 'true')).toHaveLength(1)

    wrapper.unmount()
  })

  it('keeps the two mode buttons 32 by 32 with the plain variant and the 36 step', () => {
    const controlSource = readFileSync(join(process.cwd(), 'src/06-shared/components/SegmentedControl.vue'), 'utf-8')
    const plainBlock = controlSource.slice(controlSource.indexOf('&--plain'))

    expect(plainBlock).toMatch(/width:\s*var\(--control-height-sm\)/)
    expect(plainBlock).toMatch(/height:\s*var\(--control-height-sm\)/)
    expect(plainBlock).toContain('border-radius: var(--radius-card-lg)')
    expect(tokenNumber('--control-height-sm')).toBe(32)
    expect(tokenNumber('--control-height-sm') + tokenNumber('--space-4')).toBe(36)
    expect(titlebarStyle()).not.toContain('.theme-mode-toggle')
  })

  it('renders three window buttons with the required labels and hidden icons', () => {
    const wrapper = mountTitlebar()

    for (const label of ['Свернуть окно', 'Развернуть окно', 'Закрыть окно']) {
      const button = wrapper.find(`button[aria-label="${label}"]`)
      expect(button.exists()).toBe(true)
      expect(button.attributes('type')).toBe('button')
      expect(button.find('svg').exists()).toBe(true)
      expect(button.find('svg').attributes('aria-hidden')).toBe('true')
    }

    wrapper.unmount()
  })

  it('orders the tab stops left to right: project pill, mode switch, account pill, minimize, maximize, close', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar()
    const markers = wrapper.findAll('button').map((button): string => {
      const name = `${button.attributes('aria-label') ?? ''} ${button.text()}`
      if (name.includes('Проект') || name.includes('Cordelia')) return 'project'
      if (name.includes('Аккаунт') || name.includes('Tekina')) return 'account'
      if (button.classes().includes('segmented__item')) return 'mode'
      return button.attributes('aria-label') ?? ''
    })

    const position = (marker: string): number => markers.indexOf(marker)

    expect(position('project')).toBeGreaterThanOrEqual(0)
    expect(position('account')).toBeGreaterThanOrEqual(0)
    expect(position('project')).toBeLessThan(position('mode'))
    expect(position('mode')).toBeLessThan(position('account'))
    expect(position('account')).toBeLessThan(position('Свернуть окно'))
    expect(position('Свернуть окно')).toBeLessThan(position('Развернуть окно'))
    expect(position('Развернуть окно')).toBeLessThan(position('Закрыть окно'))

    wrapper.unmount()
  })

  it('takes its height from the titlebar token and draws a 1px border-subtle underline', () => {
    const style = titlebarStyle()

    expect(style).toContain('height: var(--titlebar-height)')
    expect(style).toMatch(/&::after\s*\{[\s\S]*?height:\s*1px[\s\S]*?background:\s*var\(--border-subtle\)/)
    expect(tokenNumber('--titlebar-height')).toBe(44)
  })

  it('leaves the visible focus ring to the global focus-visible rule', () => {
    const style = titlebarStyle()
    const generalSource = readFileSync(join(process.cwd(), 'src/01-app/assets/general.scss'), 'utf-8')
    const controlSource = readFileSync(join(process.cwd(), 'src/06-shared/components/SegmentedControl.vue'), 'utf-8')
    const mixinsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')

    expect(generalSource).toMatch(/:focus-visible\s*\{[^}]*outline:\s*var\(--focus-ring\)/)
    expect(style).not.toContain('outline: none')
    expect(controlSource).toContain('mixins.segmented')
    expect(mixinsSource).toMatch(/&:focus-visible\s*\{[^}]*outline:\s*var\(--focus-ring\)/)
  })

  it('gives every window button a 46 by 44 zone and a 12px icon', () => {
    const style = titlebarStyle()

    expect(style).toContain('width: var(--window-button-width)')
    expect(style).toContain('height: var(--titlebar-height)')
    expect(style).toContain('var(--icon-size-sm)')
    expect(tokenNumber('--window-button-width')).toBe(46)
    expect(tokenNumber('--icon-size-sm')).toBe(12)
  })

  it('fills the close button with the accent on hover and the other buttons with surface-hover', () => {
    const style = titlebarStyle()
    const iconButtonSource = readFileSync(join(process.cwd(), 'src/06-shared/components/IconButton.vue'), 'utf-8')
    const mixinsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')

    expect(style).toMatch(/--close[\s\S]{0,400}var\(--login-accent\)/)
    expect(style).toMatch(/--close[\s\S]{0,400}var\(--text-on-accent\)/)
    expect(iconButtonSource).toContain('@include mixins.tool-button')
    expect(mixinsSource).toContain('$hover-bg: var(--surface-hover)')
  })

  it('renders the project cover as a 24px image with a 6px radius and the pill at 28', () => {
    seedProjects()
    const wrapper = mountTitlebar('bottom')
    const cover = wrapper.find('.titlebar__project-cover')

    expect(cover.exists()).toBe(true)
    expect(cover.element.tagName).toBe('IMG')
    expect(cover.attributes('src')).toBeTruthy()
    expect(cover.attributes('alt')).toBe('')
    expect(cover.attributes('aria-hidden')).toBe('true')

    const style = titlebarStyle()
    const pillSource = readFileSync(join(process.cwd(), 'src/03-widgets/common/Pill.vue'), 'utf-8')
    expect(pillSource).toContain('height: var(--control-height-xs)')
    expect(tokenNumber('--control-height-xs')).toBe(28)
    expect(style).toContain('@include mixins.box(var(--space-24), var(--radius-badge), false)')
    expect(style).toContain('var(--radius-badge)')
    expect(style).toMatch(/&__project-cover\s*\{[\s\S]*?object-fit:\s*cover/)
  })

  it('fills both pills with surface-light at radius 14 and caption text in login-text-secondary', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar('bottom')
    const pillSource = readFileSync(join(process.cwd(), 'src/03-widgets/common/Pill.vue'), 'utf-8')

    expect(wrapper.find('.titlebar__project-pill').classes()).toContain('pill')
    expect(wrapper.find('.titlebar__account-pill').classes()).toContain('pill')
    expect(pillSource).toContain('background: var(--surface-light)')
    expect(pillSource).toContain('border-radius: var(--radius-pill)')
    expect(pillSource).toContain('@include mixins.text(caption, secondary)')
  })

  it('inherits the window fill instead of painting its own app-bg bar', () => {
    const style = titlebarStyle()

    expect(style).not.toContain('background: var(--app-bg)')
    expect(style).not.toContain('background: var(--login-bg-form)')
  })

  it('moves the project pill left after the version and keeps the account pill before the window buttons', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar('bottom')
    const children = Array.from(wrapper.element.children as HTMLCollectionOf<Element>).map((child): string => child.className)
    const projectPill = children.findIndex((name) => name.includes('titlebar__project-pill'))

    expect(projectPill).toBeGreaterThan(children.indexOf('titlebar__version'))
    expect(children.indexOf('titlebar__actions')).toBeGreaterThan(projectPill)
    const actions = Array.from(wrapper.find('.titlebar__actions').element.children as HTMLCollectionOf<Element>).map((child): string => child.className)
    expect(actions.findIndex((name) => name.includes('theme-mode-toggle'))).toBeLessThan(
      actions.findIndex((name) => name.includes('titlebar__account-pill')),
    )
    expect(actions.findIndex((name) => name.includes('titlebar__account-pill'))).toBeLessThan(
      actions.findIndex((name) => name.includes('titlebar__window-buttons')),
    )

    wrapper.unmount()
  })

  it('sets the version in caption Inter 12 in login-text-muted', () => {
    const style = titlebarStyle()
    const version = style.match(/&__version\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(version).toContain('@include mixins.text(caption, muted)')
    expect(version).not.toContain('font-mono')
  })

  it('colors minimize and maximize icons login-text-secondary and closes with login-text-primary', () => {
    const style = titlebarStyle()

    expect(style).toMatch(/&__window-button\.icon-button\s*\{[^}]*color:\s*var\(--login-text-secondary\)/)
    expect(style).toMatch(/&__window-button--close\.icon-button\s*\{[^}]*color:\s*var\(--login-text-primary\)/)
  })

  it('rounds the account avatar in the pill as a 6px square', () => {
    const style = titlebarStyle()
    const images = style.match(/&__project-cover,\s*&__account-avatar\s*\{([\s\S]*?)\n  \}/)?.[1] ?? ''

    expect(images).toContain('@include mixins.box(var(--space-24), var(--radius-badge), false)')
    expect(images).not.toContain('var(--radius-circle)')
    expect(style).toMatch(/&__account-avatar\s*\{[^}]*image-rendering:\s*pixelated/)
  })
})

describe('Titlebar pills (TC-5)', () => {
  it('shows the project and account pills in the bottom navigation view', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar('bottom')

    expect(wrapper.find('.titlebar__project-pill').exists()).toBe(true)
    expect(wrapper.find('.titlebar__account-pill').exists()).toBe(true)

    wrapper.unmount()
  })

  it('hides both pills in the spine view', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar('spine')

    expect(wrapper.find('.titlebar__project-pill').exists()).toBe(false)
    expect(wrapper.find('.titlebar__account-pill').exists()).toBe(false)

    wrapper.unmount()
  })

  it('hides the project pill when no projects exist', () => {
    seedAccount()
    const wrapper = mountTitlebar('bottom')

    expect(wrapper.find('.titlebar__project-pill').exists()).toBe(false)

    wrapper.unmount()
  })

  it('keeps the window buttons and the account pill working without projects', async () => {
    seedAccount()
    const wrapper = mountTitlebar('bottom')

    expect(wrapper.find('.titlebar__account-pill').exists()).toBe(true)
    await wrapper.find('button[aria-label="Свернуть окно"]').trigger('click')

    expect(windowApi.minimizeWindow).toHaveBeenCalledOnce()

    wrapper.unmount()
  })

  it('hides the account pill without a saved account', () => {
    seedProjects()
    const wrapper = mountTitlebar('bottom')

    expect(wrapper.find('.titlebar__account-pill').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the account pill with a saved account even when no session is active', () => {
    seedProjects()
    const accountsStore = useAccountsStore()
    accountsStore.setLogins('Cordelia', ['Arvey'])
    accountsStore.session = null
    const wrapper = mountTitlebar('bottom')
    const pill = wrapper.find('.titlebar__account-pill')

    expect(pill.exists()).toBe(true)
    expect(pill.text()).toContain('Arvey')

    wrapper.unmount()
  })

  it('shows only the cover and the identicon on both pills and hides the version when labels is false', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar('bottom', false)

    expect(wrapper.find('.titlebar__project-pill .pill__label').text()).toBe('')
    expect(wrapper.find('.titlebar__project-pill .titlebar__project-chevron').exists()).toBe(false)
    expect(wrapper.find('.titlebar__account-pill .pill__label').text()).toBe('')
    expect(wrapper.find('.titlebar__project-pill .titlebar__project-cover').exists()).toBe(true)
    expect(wrapper.find('.titlebar__account-pill .titlebar__account-avatar').exists()).toBe(true)
    expect(wrapper.find('.titlebar__version').exists()).toBe(false)

    wrapper.unmount()
  })

  it('emits the clicked pill rectangle to the shell', async () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar('bottom')
    const pills = wrapper.findAll('button').filter((button) => {
      const name = `${button.attributes('aria-label') ?? ''} ${button.text()}`
      return name.includes('Проект') || name.includes('Cordelia') || name.includes('Аккаунт') || name.includes('Tekina')
    })

    await pills[0]?.trigger('click')
    await pills[1]?.trigger('click')

    expect(wrapper.emitted('open-project')?.[0]).toEqual([RECT])
    expect(wrapper.emitted('open-account')?.[0]).toEqual([RECT])

    wrapper.unmount()
  })
})

describe('Titlebar window buttons (TC-6)', () => {
  it('calls minimizeWindow, toggleMaximizeWindow and closeWindow from the three buttons', async () => {
    const wrapper = mountTitlebar()

    await wrapper.find('button[aria-label="Свернуть окно"]').trigger('click')
    await maximizeButton(wrapper).trigger('click')
    await wrapper.find('button[aria-label="Закрыть окно"]').trigger('click')

    expect(windowApi.minimizeWindow).toHaveBeenCalledOnce()
    expect(windowApi.toggleMaximizeWindow).toHaveBeenCalledOnce()
    expect(windowApi.closeWindow).toHaveBeenCalledOnce()

    wrapper.unmount()
  })

  it('closes through closeWindow instead of hiding the window or exiting the app', async () => {
    const wrapper = mountTitlebar()

    await wrapper.find('button[aria-label="Закрыть окно"]').trigger('click')

    expect(windowApi.closeWindow).toHaveBeenCalledOnce()
    expect(forbiddenApi.hideMainWindow).not.toHaveBeenCalled()
    expect(forbiddenApi.exitLauncher).not.toHaveBeenCalled()

    wrapper.unmount()
  })
})

describe('Titlebar drag region (TC-7)', () => {
  it('marks only the bar itself with data-tauri-drag-region', () => {
    seedProjects()
    seedAccount()
    const wrapper = mountTitlebar()
    const marked = wrapper.findAll('[data-tauri-drag-region]')

    expect(marked).toHaveLength(1)
    expect(marked[0]?.element).toBe(wrapper.find('header.titlebar').element)
    expect(wrapper.find('.titlebar__project-pill').attributes('data-tauri-drag-region')).toBeUndefined()
    expect(wrapper.find('.titlebar__account-pill').attributes('data-tauri-drag-region')).toBeUndefined()
    expect(wrapper.find('.theme-mode-toggle').attributes('data-tauri-drag-region')).toBeUndefined()
    for (const button of wrapper.findAll('button')) {
      expect(button.attributes('data-tauri-drag-region')).toBeUndefined()
    }

    wrapper.unmount()
  })

  it('leaves dragging and double-click maximizing to the Tauri script without its own mouse handler', () => {
    const source = titlebarSource()

    expect(source).not.toMatch(/@mousedown|@dblclick/)
    expect(source).not.toMatch(/addEventListener\(\s*['"](?:mousedown|dblclick)['"]/)
  })
})

describe('Titlebar maximize state (TC-8)', () => {
  it('starts from isWindowMaximized and shows the restore label when maximized', async () => {
    windowApi.isWindowMaximized.mockResolvedValue(true)
    const wrapper = mountTitlebar()
    await flushPromises()
    await nextTick()

    expect(windowApi.isWindowMaximized).toHaveBeenCalled()
    expect(windowApi.onWindowResized).toHaveBeenCalledOnce()
    expect(restoreButton(wrapper).exists()).toBe(true)
    expect(maximizeButton(wrapper).exists()).toBe(false)

    wrapper.unmount()
  })

  it('updates the label and the icon from the window resize event', async () => {
    windowApi.isWindowMaximized.mockResolvedValue(true)
    const wrapper = mountTitlebar()
    await flushPromises()
    await nextTick()
    const restoreIcon = restoreButton(wrapper).find('svg').html()

    windowApi.isWindowMaximized.mockResolvedValue(false)
    resizeCallback?.()
    await flushPromises()
    await nextTick()

    const maximize = maximizeButton(wrapper)
    expect(maximize.exists()).toBe(true)
    expect(maximize.find('svg').html()).not.toBe(restoreIcon)

    wrapper.unmount()
  })

  it('always calls toggleMaximizeWindow from the maximize button, in both states', async () => {
    windowApi.isWindowMaximized.mockResolvedValue(true)
    const wrapper = mountTitlebar()
    await flushPromises()
    await nextTick()

    await restoreButton(wrapper).trigger('click')

    expect(windowApi.toggleMaximizeWindow).toHaveBeenCalledOnce()

    wrapper.unmount()
  })

  it('reports a failed window state read and keeps the bar mounted', async () => {
    const failure = new Error('окно недоступно')
    windowApi.isWindowMaximized.mockRejectedValueOnce(failure)
    const wrapper = mountTitlebar()
    await flushPromises()
    await nextTick()

    expect(reportError).toHaveBeenCalledOnce()
    expect(reportError).toHaveBeenCalledWith(expect.stringMatching(/[А-Яа-яЁё]/), failure)
    expect(wrapper.find('header.titlebar').exists()).toBe(true)
    expect(maximizeButton(wrapper).exists()).toBe(true)

    wrapper.unmount()
  })

  it('reports a failed resize subscription and keeps the bar mounted', async () => {
    const failure = new Error('подписка недоступна')
    windowApi.onWindowResized.mockRejectedValueOnce(failure)
    const wrapper = mountTitlebar()
    await flushPromises()
    await nextTick()

    expect(reportError).toHaveBeenCalledOnce()
    expect(reportError).toHaveBeenCalledWith(expect.stringMatching(/[А-Яа-яЁё]/), failure)
    expect(wrapper.find('header.titlebar').exists()).toBe(true)

    wrapper.unmount()
  })

  it('unsubscribes when the bar unmounts while the resize subscription is pending', async () => {
    let resolveListen: (unlisten: UnlistenFn) => void = () => {}
    windowApi.onWindowResized.mockReturnValueOnce(
      new Promise<UnlistenFn>((resolve) => {
        resolveListen = resolve
      }),
    )
    const wrapper = mountTitlebar()
    await flushPromises()
    expect(windowApi.onWindowResized).toHaveBeenCalledOnce()

    wrapper.unmount()
    const lateUnlisten = vi.fn()
    resolveListen(lateUnlisten)
    await flushPromises()

    expect(lateUnlisten).toHaveBeenCalledOnce()
  })

  it('drops the resize subscription when the bar unmounts', async () => {
    const wrapper = mountTitlebar()
    await flushPromises()
    await nextTick()

    expect(unlisten).not.toHaveBeenCalled()
    wrapper.unmount()

    expect(unlisten).toHaveBeenCalledOnce()
  })
})

describe('Titlebar window failures (TC-44)', () => {
  it('reports a rejected minimize and keeps the bar and the button usable', async () => {
    const failure = new Error('окно недоступно')
    windowApi.minimizeWindow.mockRejectedValueOnce(failure)
    const wrapper = mountTitlebar()
    const button = wrapper.find('button[aria-label="Свернуть окно"]')

    await button.trigger('click')
    await flushPromises()

    expect(reportError).toHaveBeenCalledOnce()
    expect(reportError).toHaveBeenCalledWith(expect.stringMatching(/[А-Яа-яЁё]/), failure)
    expect(wrapper.find('header.titlebar').exists()).toBe(true)
    expect(button.attributes('disabled')).toBeUndefined()

    await button.trigger('click')
    await flushPromises()

    expect(windowApi.minimizeWindow).toHaveBeenCalledTimes(2)
    expect(wrapper.find('header.titlebar').exists()).toBe(true)

    wrapper.unmount()
  })

  it('reports a rejected close and retries the call on the next click', async () => {
    const failure = new Error('окно недоступно')
    windowApi.closeWindow.mockRejectedValueOnce(failure)
    const wrapper = mountTitlebar()
    const button = wrapper.find('button[aria-label="Закрыть окно"]')

    await button.trigger('click')
    await flushPromises()

    expect(reportError).toHaveBeenCalledOnce()
    expect(reportError).toHaveBeenCalledWith(expect.stringMatching(/[А-Яа-яЁё]/), failure)
    expect(button.attributes('disabled')).toBeUndefined()

    await button.trigger('click')
    await flushPromises()

    expect(windowApi.closeWindow).toHaveBeenCalledTimes(2)

    wrapper.unmount()
  })
})
