import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore } from '@/05-entities'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'
import { stubMatchMedia, stubOffsetParent } from '@/test-support/dom'
import Settings from '../Settings.vue'

const currentRoute = { name: 'SettingsLauncher' }
const routerPush = vi.fn()
const routerReplace = vi.fn()

vi.mock('vue-router', () => ({
  useRouter: (): { push: (location: unknown) => void; replace: (location: unknown) => void } => ({
    push: routerPush,
    replace: routerReplace,
  }),
  useRoute: (): { name: string } => currentRoute,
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
    useSettingsDirtyGuard: (): void => {},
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
  setActivePinia(createPinia())
  currentRoute.name = 'SettingsLauncher'
  const core = useCoreStore()
  setProjectScope(core, 'proj')
  core.setProjectConfig(makeProjectConfig({ online: true }))
})

const mountSettings = () =>
  mount(Settings, {
    attachTo: document.body,
    global: {
      stubs: {
        'router-view': true,
      },
    },
  })

describe('Settings', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
    routerPush.mockClear()
    routerReplace.mockClear()
  })

  it('renders only the active section through the route outlet without an outer heading or tabs', () => {
    const wrapper = mountSettings()

    expect(wrapper.find('.settings-page__title').exists()).toBe(false)
    expect(wrapper.find('.settings-tabs').exists()).toBe(false)
    expect(wrapper.find('router-view-stub').exists()).toBe(true)

    wrapper.unmount()
  })

  it('redirects off the account tab to the launcher tab when the project is offline', () => {
    currentRoute.name = 'SettingsAccount'
    useCoreStore().setProjectConfig(makeProjectConfig({ online: false }))
    const wrapper = mountSettings()

    expect(routerReplace).toHaveBeenCalledWith({ name: 'SettingsLauncher' })

    wrapper.unmount()
  })

  it('keeps the account tab until the project config is loaded', () => {
    currentRoute.name = 'SettingsAccount'
    useCoreStore().dropProjectConfig('proj')
    const wrapper = mountSettings()

    expect(routerReplace).not.toHaveBeenCalled()

    wrapper.unmount()
  })

  it('leaves the other tabs alone when the project is offline', () => {
    currentRoute.name = 'SettingsProject'
    useCoreStore().setProjectConfig(makeProjectConfig({ online: false }))
    const wrapper = mountSettings()

    expect(routerReplace).not.toHaveBeenCalled()

    wrapper.unmount()
  })
})
