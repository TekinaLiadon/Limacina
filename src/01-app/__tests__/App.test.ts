import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { defineComponent, h, nextTick, ref, type VNode } from 'vue'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import App from '../App.vue'
import { PushNotification } from '@/06-shared'
import { useCoreStore, useNotificationStore } from '@/05-entities'

const currentRoute = { name: 'Accounts' }
const startConsoleStream = vi.fn()
const startLaunchStepsStream = vi.fn()
const startSystemNotifications = vi.fn()
const startServerStatusSync = vi.fn()
const startServerAvailabilitySync = vi.fn()
const startGameSessionSync = vi.fn()
const retryInit = vi.fn()
const startSyncWarnings = vi.fn()
const startProjectSync = vi.fn()

vi.mock('vue-router', () => ({
  useRouter: (): { replace: (location: unknown) => void } => ({ replace: vi.fn() }),
  useRoute: (): { name: string } => currentRoute,
}))

vi.mock('@/04-features', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/04-features')>()
  const { ref: createRef } = await import('vue')
  return {
    ...actual,
    useAppInit: () => ({ preloaderText: createRef('Загрузка'), startupError, retryInit }),
    useTheme: () => ({ isSwitching: createRef(false), switchDirection: createRef('dark-to-light') }),
    useConsoleStream: () => ({ startConsoleStream }),
    useLaunchStepsStream: () => ({ startLaunchStepsStream }),
    useSystemNotifications: () => ({ startSystemNotifications }),
    useServerStatus: () => ({ startServerStatusSync }),
    useServerAvailability: () => ({ startServerAvailabilitySync }),
    useGameSession: () => ({ startGameSessionSync }),
    useCpmProjectOpen: (): void => {},
    useAppNavigation: () => ({ isDebugTabVisible }),
    useOptionalMods: () => ({ startSyncWarnings, startProjectSync }),
  }
})

const listenLaunchStepsSpy = vi.hoisted(() => vi.fn())

vi.mock('@/06-shared/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/06-shared/api')>()
  return {
    ...actual,
    listenLaunchSteps: listenLaunchStepsSpy,
  }
})

const startupError = ref('')
const isDebugTabVisible = ref(false)

let pinia: Pinia

beforeEach((): void => {
  pinia = createPinia()
  setActivePinia(pinia)
  startupError.value = ''
  isDebugTabVisible.value = false
  currentRoute.name = 'Accounts'
  startSyncWarnings.mockClear()
  startProjectSync.mockClear()
  listenLaunchStepsSpy.mockClear()
})

afterEach((): void => {
  retryInit.mockClear()
})

const AppLayoutStub = defineComponent({
  name: 'AppLayoutStub',
  props: { showDebug: { type: Boolean, required: true } },
  setup: () => (): VNode => h('div', { class: 'app-layout-stub' }),
})

const mountApp = () =>
  mount(App, {
    global: {
      plugins: [pinia],
      stubs: {
        AppLayout: AppLayoutStub,
        Preloader: true,
        StartupError: true,
        PushNotification: true,
        ConfirmPopup: true,
        ThemeSwitchAnimation: true,
        'router-view': true,
      },
    },
  })

type AppWrapper = ReturnType<typeof mountApp>

const findLayout = (wrapper: AppWrapper) => wrapper.findComponent(AppLayoutStub)

const notification = (wrapper: AppWrapper) => wrapper.findComponent(PushNotification)

describe('App layers', () => {
  it('shows only the preloader while the launcher is starting', () => {
    const wrapper = mountApp()

    expect(wrapper.find('preloader-stub').exists()).toBe(true)
    expect(findLayout(wrapper).exists()).toBe(false)
    expect(wrapper.find('router-view-stub').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the startup error above the layout', () => {
    useCoreStore().isLoading = false
    startupError.value = 'Не удалось получить данные лаунчера'
    const wrapper = mountApp()

    expect(wrapper.find('startup-error-stub').exists()).toBe(true)
    expect(findLayout(wrapper).exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-30: renders the shell on regular routes and only the route view on Setup', () => {
    useCoreStore().isLoading = false
    const layout = mountApp()

    expect(findLayout(layout).exists()).toBe(true)
    expect(layout.find('router-view-stub').exists()).toBe(false)
    layout.unmount()

    currentRoute.name = 'Setup'
    const fullscreen = mountApp()

    expect(findLayout(fullscreen).exists()).toBe(false)
    expect(fullscreen.find('router-view-stub').exists()).toBe(true)
    fullscreen.unmount()
  })

  it('passes the debug flag to the layout', async () => {
    useCoreStore().isLoading = false
    isDebugTabVisible.value = true
    const wrapper = mountApp()

    await nextTick()
    expect(findLayout(wrapper).props('showDebug')).toBe(true)

    wrapper.unmount()
  })

  it('keeps no fixed version block, the version lives in the titlebar', () => {
    useCoreStore().isLoading = false
    useCoreStore().version = '0.9.0'
    const wrapper = mountApp()

    expect(wrapper.find('.app__version').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-1: starts the optional mods sync from the mocked composable without touching the Tauri IPC', () => {
    useCoreStore().isLoading = false
    const wrapper = mountApp()

    expect(startSyncWarnings).toHaveBeenCalledTimes(1)
    expect(startProjectSync).toHaveBeenCalledTimes(1)
    expect(listenLaunchStepsSpy).not.toHaveBeenCalled()

    wrapper.unmount()
  })
})

describe('notification tone (TC-48)', () => {
  it('TC-48: passes the tone of the notification store to PushNotification', async () => {
    useCoreStore().isLoading = false
    const wrapper = mountApp()

    useNotificationStore().show('Аккаунт удалён', 3000, 'error')
    await nextTick()

    expect(notification(wrapper).props('tone')).toBe('error')
    expect(notification(wrapper).props('message')).toBe('Аккаунт удалён')

    wrapper.unmount()
  })

  it('TC-48: without a tone keeps the neutral notification and the store text', async () => {
    useCoreStore().isLoading = false
    const wrapper = mountApp()

    useNotificationStore().show('Проект сохранён')
    await nextTick()

    expect(notification(wrapper).props('tone')).toBe('neutral')
    expect(notification(wrapper).props('message')).toBe('Проект сохранён')

    wrapper.unmount()
  })
})
