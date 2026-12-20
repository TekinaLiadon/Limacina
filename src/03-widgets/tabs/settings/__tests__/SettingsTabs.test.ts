import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { mount } from '@vue/test-utils'
import { stubMatchMedia, stubOffsetParent } from '@/test-support/dom'
import SettingsTabs from '../SettingsTabs.vue'
import { SegmentedControl } from '@/06-shared'

const routeState = vi.hoisted(() => ({ name: 'SettingsLauncher' }))
const routerPush = vi.hoisted(() => vi.fn())

vi.mock('vue-router', () => ({
  useRouter: (): { push: (location: unknown) => void } => ({ push: routerPush }),
  useRoute: (): { name: string } => routeState,
}))

const navItems = [
  { key: 'launcher', label: 'Лаунчер', routeName: 'SettingsLauncher', isAvailable: true, reason: '' },
  { key: 'project', label: 'Проект', routeName: 'SettingsProject', isAvailable: true, reason: '' },
  { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: false, reason: 'Проект ещё не инициализирован' },
]

vi.mock('@/04-features', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/04-features')>()
  return {
    ...actual,
    useSettingsNav: () => ({ items: ref(navItems) }),
  }
})

let restoreOffsetParent: () => void = () => {}

beforeAll((): void => {
  restoreOffsetParent = stubOffsetParent()
  stubMatchMedia()
})

afterAll((): void => {
  restoreOffsetParent()
  vi.unstubAllGlobals()
})

beforeEach((): void => {
  routeState.name = 'SettingsLauncher'
  navItems[2] = { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: false, reason: 'Проект ещё не инициализирован' }
})

const setGameTabAvailable = (): void => {
  navItems[2] = { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: true, reason: '' }
}

const mountTabs = () =>
  mount(SettingsTabs, {
    attachTo: document.body,
    slots: { default: '<div class="settings-tabs__probe">Панель</div>' },
  })

describe('SettingsTabs', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
    routerPush.mockClear()
  })

  it('renders the tabs through the shared segmented control with manual activation', () => {
    const wrapper = mountTabs()

    const control = wrapper.findComponent(SegmentedControl)
    expect(control.exists()).toBe(true)
    const controlProps = control.vm.$props as unknown as Record<string, unknown>
    expect(controlProps.semantics).toBe('tabs')
    expect(controlProps.activation).toBe('manual')
    expect(controlProps.stretch).toBe(true)
    expect(control.classes()).toContain('settings-tabs__list')

    wrapper.unmount()
  })

  it('names an unavailable tab by its reason and enables it once it becomes available', () => {
    const wrapper = mountTabs()

    const bubbles = wrapper.findAll('[role="tooltip"]')
    expect(bubbles.map((node) => node.text())).toEqual(['', '', 'Проект ещё не инициализирован'])
    expect(wrapper.find('#settings-tab-game').attributes('disabled')).toBeDefined()

    wrapper.unmount()
    document.body.innerHTML = ''

    setGameTabAvailable()
    const reopened = mountTabs()

    expect(reopened.findAll('[role="tooltip"]').map((node) => node.text())).toEqual(['', '', ''])
    expect(reopened.find('#settings-tab-game').attributes('disabled')).toBeUndefined()

    reopened.unmount()
    document.body.innerHTML = ''
  })

  it('labels the tablist and gives every tab an id, controls and roving tabindex', () => {
    const wrapper = mountTabs()

    const tablist = wrapper.find('[role="tablist"]')
    expect(tablist.attributes('aria-label')).toBe('Настройки')

    const tabs = wrapper.findAll('[role="tab"]')
    expect(tabs).toHaveLength(3)

    const active = wrapper.find('#settings-tab-launcher')
    expect(active.attributes('role')).toBe('tab')
    expect(active.attributes('aria-selected')).toBe('true')
    expect(active.attributes('tabindex')).toBe('0')
    expect(active.attributes('aria-controls')).toBe('settings-tabpanel')

    const inactive = wrapper.find('#settings-tab-project')
    expect(inactive.attributes('aria-selected')).toBe('false')
    expect(inactive.attributes('tabindex')).toBe('-1')

    const unavailable = wrapper.find('#settings-tab-game')
    expect(unavailable.attributes('tabindex')).toBe('-1')

    wrapper.unmount()
  })

  it('binds the tabpanel to the active tab and renders the slot inside it', () => {
    routeState.name = 'SettingsProject'
    const wrapper = mountTabs()

    const panel = wrapper.find('[role="tabpanel"]')
    expect(panel.attributes('id')).toBe('settings-tabpanel')
    expect(panel.attributes('aria-labelledby')).toBe('settings-tab-project')
    expect(panel.find('.settings-tabs__probe').exists()).toBe(true)

    wrapper.unmount()
  })

  it('moves the roving focus with arrow keys and wraps at the ends', async () => {
    routeState.name = 'SettingsProject'
    setGameTabAvailable()
    const wrapper = mountTabs()

    const active = wrapper.find('#settings-tab-project')
    ;(active.element as HTMLElement).focus()
    active.trigger('keydown', { key: 'ArrowRight' })
    expect(document.activeElement?.id).toBe('settings-tab-game')

    const last = wrapper.find('#settings-tab-game')
    ;(last.element as HTMLElement).focus()
    last.trigger('keydown', { key: 'ArrowRight' })
    expect(document.activeElement?.id).toBe('settings-tab-launcher')

    const first = wrapper.find('#settings-tab-launcher')
    ;(first.element as HTMLElement).focus()
    first.trigger('keydown', { key: 'ArrowLeft' })
    expect(document.activeElement?.id).toBe('settings-tab-game')
    expect(routerPush).not.toHaveBeenCalled()

    wrapper.unmount()
  })

  it('skips unavailable tabs when moving the focus', () => {
    const wrapper = mountTabs()

    const first = wrapper.find('#settings-tab-launcher')
    ;(first.element as HTMLElement).focus()
    first.trigger('keydown', { key: 'ArrowRight' })
    expect(document.activeElement?.id).toBe('settings-tab-project')

    const second = wrapper.find('#settings-tab-project')
    ;(second.element as HTMLElement).focus()
    second.trigger('keydown', { key: 'ArrowRight' })
    expect(document.activeElement?.id).toBe('settings-tab-launcher')

    wrapper.unmount()
  })

  it('navigates only available tabs on click', async () => {
    const wrapper = mountTabs()

    await wrapper.find('#settings-tab-project').trigger('click')
    expect(routerPush).toHaveBeenCalledWith({ name: 'SettingsProject' })

    await wrapper.find('#settings-tab-game').trigger('click')
    expect(routerPush).toHaveBeenCalledTimes(1)

    await wrapper.find('#settings-tab-launcher').trigger('click')
    expect(routerPush).toHaveBeenCalledTimes(1)

    wrapper.unmount()
  })
})
