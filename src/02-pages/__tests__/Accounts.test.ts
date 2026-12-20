import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import {
  authLogins,
  authRefresh,
  getGameState,
  getSessionInfo,
  loadSettingsProject,
  saveCurrentProject,
} from '@/06-shared/api'
import {
  useAccountsStore,
  useCoreStore,
  useLaunchStore,
} from '@/05-entities'
import { useProjectSwitch } from '@/04-features/project-switch/useProjectSwitch'
import { provideShellMenus } from '@/04-features/shell-menus/useShellMenus'
import { NoProjectsState } from '@/03-widgets'
import Accounts from '../Accounts.vue'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectNames, setProjectScope } from '@/test-support/projectScope'

const router = vi.hoisted(() => ({ push: vi.fn() }))

vi.mock('vue-router', () => ({
  useRouter: (): { push: typeof router.push } => router,
}))

const readiness = vi.hoisted(() => ({
  getLaunchReadiness: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  getGameState: vi.fn(),
  getLaunchReadiness: readiness.getLaunchReadiness,
  getSessionInfo: vi.fn(),
  loadSettingsProject: vi.fn(),
  saveCurrentProject: vi.fn(),
}))

const mountPage = () =>
  mount(Accounts, {
    global: {
      stubs: {
        LaunchScene: true,
      },
    },
  })

type PageWrapper = ReturnType<typeof mountPage>

const scene = (wrapper: PageWrapper) => wrapper.findComponent({ name: 'LaunchScene' })

const readinessResponse = (): object => ({
  project: 'proj',
  java: { state: 'ready', reason: null },
  files: { state: 'ready', reason: null },
  mods: { state: 'not_needed', reason: null },
})

describe('Accounts', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    router.push.mockReset()
    readiness.getLaunchReadiness.mockReset()
    readiness.getLaunchReadiness.mockResolvedValue(readinessResponse())
    vi.mocked(authLogins).mockReset()
    vi.mocked(authRefresh).mockReset().mockResolvedValue(undefined)
    vi.mocked(getGameState).mockReset()
    vi.mocked(getSessionInfo).mockReset()
    vi.mocked(loadSettingsProject).mockReset()
    vi.mocked(saveCurrentProject).mockReset()
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(getGameState).mockResolvedValue([])
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    vi.mocked(loadSettingsProject).mockResolvedValue(makeProjectConfig())
    setProjectNames(useCoreStore(), ['proj'])
    setProjectScope(useCoreStore(), 'proj')
  })

  it('TC-32: shows the no projects state with the add profile action', async () => {
    const core = useCoreStore()
    setProjectNames(core, [])
    const wrapper = mountPage()

    expect(wrapper.findComponent(NoProjectsState).exists()).toBe(true)
    expect(scene(wrapper).exists()).toBe(false)

    const addProfile = wrapper.findAll('button').find((button) => button.text() === 'Добавить профиль')
    await addProfile?.trigger('click')

    expect(router.push).toHaveBeenCalledWith({ name: 'AddProfile' })

    wrapper.unmount()
  })

  it('TC-17: routes the add profile action of the profile row to the AddProfile page', async () => {
    const wrapper = mountPage()

    scene(wrapper).vm.$emit('add-profile')
    await nextTick()

    expect(router.push).toHaveBeenCalledWith({ name: 'AddProfile' })

    wrapper.unmount()
  })

  it('TC-18: routes the files action of the mods row to the project settings for either profile type', async () => {
    const core = useCoreStore()
    for (const online of [true, false]) {
      router.push.mockClear()
      core.setProjectConfig(makeProjectConfig({ online }))
      const wrapper = mountPage()

      scene(wrapper).vm.$emit('readiness-action', 'mods')
      await nextTick()

      expect(router.push).toHaveBeenCalledWith({ name: 'SettingsProject' })
      expect(router.push).not.toHaveBeenCalledWith({ name: 'Mods' })

      wrapper.unmount()
    }
  })

  it('TC-49: routes every not-ready node action to the project settings', async () => {
    const wrapper = mountPage()

    for (const nodeId of ['java', 'files', 'mods']) {
      router.push.mockClear()
      scene(wrapper).vm.$emit('readiness-action', nodeId)
      await nextTick()
      expect(router.push).toHaveBeenCalledWith({ name: 'SettingsProject' })
    }

    wrapper.unmount()
  })

  it('TC-24: follows the account selected in the shell menu', async () => {
    const accounts = useAccountsStore()
    accounts.setLogins('proj', ['alice', 'bob'])
    const wrapper = mountPage()

    accounts.selectedUsername = 'bob'
    await nextTick()

    expect(scene(wrapper).props('username')).toBe('bob')
    expect(scene(wrapper).props('hasSession')).toBe(false)

    accounts.session = { username: 'bob', uuid: 'u-bob' }
    await nextTick()

    expect(scene(wrapper).props('hasSession')).toBe(true)
    expect(scene(wrapper).props('username')).toBe('bob')

    wrapper.unmount()
  })

  it('forwards the toolbar menu buttons to the shell menu openers', async () => {
    const openAccountMenu = vi.fn()
    const openProjectMenu = vi.fn()
    const rect = { x: 10, y: 20, width: 100, height: 32, top: 20, right: 110, bottom: 52, left: 10, toJSON: () => ({}) } as DOMRect
    const Host = defineComponent({
      setup: () => {
        provideShellMenus({ openAccountMenu, openProjectMenu })
        return () => h(Accounts)
      },
    })
    const wrapper = mount(Host, { global: { stubs: { LaunchScene: true } } })
    const sceneWrapper = wrapper.findComponent({ name: 'LaunchScene' })
    sceneWrapper.vm.$emit('open-account', rect)
    sceneWrapper.vm.$emit('open-project', rect)
    await nextTick()

    expect(openAccountMenu).toHaveBeenCalledWith(rect)
    expect(openProjectMenu).toHaveBeenCalledWith(rect)

    wrapper.unmount()
  })

  it('TC-26: keeps several running sessions in the session panel', async () => {
    useLaunchStore().gameUsernames = ['alice', 'bob']
    const wrapper = mountPage()

    expect(scene(wrapper).props('sessionUsernames')).toEqual(['alice', 'bob'])

    wrapper.unmount()
  })

  it('TC-26: retries the account list from the load error action', async () => {
    vi.mocked(authLogins).mockRejectedValueOnce(new Error('backend down'))
    const wrapper = mountPage()
    await vi.waitFor(() => expect(scene(wrapper).props('loginsError')).toBe('backend down'))

    vi.mocked(authLogins).mockResolvedValueOnce([])
    scene(wrapper).vm.$emit('retry-logins')
    await vi.waitFor(() => expect(authLogins).toHaveBeenCalledTimes(2))
    await vi.waitFor(() => expect(scene(wrapper).props('loginsError')).toBe(''))

    wrapper.unmount()
  })

  it('passes the measured banner content width to the scene and follows resize observations', async () => {
    const state: { observed: Element | null; notify: (entries: ResizeObserverEntry[]) => void } = {
      observed: null,
      notify: (): void => {},
    }
    class ResizeObserverStub {
      constructor(callback: (entries: ResizeObserverEntry[]) => void) {
        state.notify = callback
      }
      observe(target: Element): void {
        state.observed = target
      }
      disconnect(): void {}
    }
    vi.stubGlobal('ResizeObserver', ResizeObserverStub)
    try {
      const wrapper = mountPage()
      expect(state.observed?.classList.contains('accounts-page')).toBe(true)
      state.notify([{ contentRect: { width: 720 }, borderBoxSize: [{ inlineSize: 752 }] } as unknown as ResizeObserverEntry])
      await nextTick()

      expect(scene(wrapper).props('width')).toBe(720)
      expect(wrapper.find('.accounts-page').classes()).toContain('accounts-page--narrow')
      state.notify([{ contentRect: { width: 904 }, borderBoxSize: [{ inlineSize: 960 }] } as unknown as ResizeObserverEntry])
      await nextTick()
      expect(scene(wrapper).props('width')).toBe(904)
      expect(wrapper.find('.accounts-page').classes()).not.toContain('accounts-page--narrow')
      wrapper.unmount()
    } finally {
      vi.unstubAllGlobals()
    }
  })

  it('TC-26: covers the scene with the project switch preloader', async () => {
    const core = useCoreStore()
    setProjectNames(core, ['proj', 'beta'])
    let releaseSwitch: () => void = () => {}
    vi.mocked(saveCurrentProject).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseSwitch = resolve
        }),
    )
    vi.mocked(loadSettingsProject).mockResolvedValue(makeProjectConfig({ online: true }))
    const pendingSwitch = useProjectSwitch().selectProject('beta')
    await vi.waitFor(() => expect(useProjectSwitch().isSwitching.value).toBe(true))

    const wrapper = mountPage()

    expect(wrapper.find('.preloader').exists()).toBe(true)
    expect(scene(wrapper).exists()).toBe(false)

    releaseSwitch()
    await pendingSwitch
    wrapper.unmount()
  })
})
