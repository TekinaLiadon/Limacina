import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, type Ref } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import {
  authLogins,
  authRefresh,
  cancelLaunch,
  clearSession,
  deleteAccount,
  downloadJava,
  downloadMinecraft,
  exitLauncher,
  getGameState,
  getSessionInfo,
  initializeProject,
  loadInstallJournal,
  loadSettingsProject,
  saveCurrentProject,
  setInitialized,
  startMinecraft,
} from '@/06-shared/api'
import {
  useAccountsStore,
  useCoreStore,
  useLaunchStore,
  useNotificationStore,
  useServerStore,
} from '@/05-entities'
import type { ProjectConfig, StepProgressItem } from '@/06-shared'
import { useAccountsPage } from '../useAccountsPage'
import { useProjectSwitch } from '@/04-features/project-switch/useProjectSwitch'
import { withSetup } from '@/test-support/withSetup'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectNames, setProjectScope } from '@/test-support/projectScope'

const stubs = vi.hoisted(() => ({
  executeSteps: vi.fn(),
  sendSystemNotification: vi.fn(),
  isIntegrityCheckRunning: vi.fn(),
  getLaunchReadiness: vi.fn(),
  copyToClipboard: vi.fn(),
  useRealGameLaunch: false,
}))

const streamStubs = vi.hoisted(() => ({
  prefillLaunchSteps: vi.fn(),
  resetLaunchSteps: vi.fn(),
  flushLaunchSteps: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  cancelLaunch: vi.fn(),
  clearSession: vi.fn(),
  deleteAccount: vi.fn(),
  downloadJava: vi.fn(),
  downloadMinecraft: vi.fn(),
  exitLauncher: vi.fn(),
  getGameState: vi.fn(),
  getLaunchReadiness: stubs.getLaunchReadiness,
  getSessionInfo: vi.fn(),
  initializeProject: vi.fn(),
  listenGameExit: vi.fn(async (): Promise<() => void> => () => {}),
  listenGameStarted: vi.fn(async (): Promise<() => void> => () => {}),
  loadInstallJournal: vi.fn(),
  loadSettingsProject: vi.fn(),
  saveCurrentProject: vi.fn(),
  setInitialized: vi.fn(),
  startMinecraft: vi.fn(),
}))

vi.mock('@/04-features/game-launch/useLaunchStepsStream', () => ({
  useLaunchStepsStream: () => streamStubs,
}))

vi.mock('@/04-features/game-launch/useGameLaunch', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/04-features/game-launch/useGameLaunch')>()
  return {
    ...actual,
    useGameLaunch: (): ReturnType<typeof actual.useGameLaunch> =>
      stubs.useRealGameLaunch
        ? actual.useGameLaunch()
        : {
            launchSteps: computed((): StepProgressItem[] => []),
            activeProgress: computed((): number => 0),
            executeSteps: stubs.executeSteps,
          },
  }
})

vi.mock('@/04-features/integrity-check/useIntegrityCheck', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/04-features/integrity-check/useIntegrityCheck')>()),
  isIntegrityCheckRunning: (...args: unknown[]) => stubs.isIntegrityCheckRunning(...args),
}))

vi.mock('@/04-features', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/04-features')>()),
  useSystemNotifications: () => ({
    sendSystemNotification: stubs.sendSystemNotification,
    startSystemNotifications: async (): Promise<void> => {},
  }),
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  copyToClipboard: stubs.copyToClipboard,
}))

interface RingNode {
  id: string
  state: string
  reason: string
  isLit: boolean
  action: string | null
}

interface RingModel {
  nodes: RingNode[]
}

interface ReadinessPageContract {
  readiness: Ref<RingModel | null>
}

interface ReadinessNodeResponse {
  state: string
  reason: string | null
}

interface ReadinessResponse {
  project: string
  java: ReadinessNodeResponse
  files: ReadinessNodeResponse
  mods: ReadinessNodeResponse
}

const readinessResponse = (overrides: Partial<Omit<ReadinessResponse, 'project'>> = {}): ReadinessResponse => ({
  project: 'proj',
  java: { state: 'ready', reason: null },
  files: { state: 'ready', reason: null },
  mods: { state: 'not_needed', reason: null },
  ...overrides,
})

const readinessContract = (page: ReturnType<typeof useAccountsPage>): ReadinessPageContract =>
  page as unknown as ReadinessPageContract

const ringOf = (page: ReturnType<typeof useAccountsPage>): Ref<RingModel | null> => {
  const { readiness } = readinessContract(page)
  expect(readiness, 'useAccountsPage должен отдавать модель кольца в поле readiness').toBeDefined()
  return readiness
}

const ringNode = (page: ReturnType<typeof useAccountsPage>, id: string): RingNode | undefined =>
  ringOf(page).value?.nodes.find((node) => node.id === id)

describe('useAccountsPage', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    stubs.executeSteps.mockReset()
    stubs.sendSystemNotification.mockReset()
    stubs.isIntegrityCheckRunning.mockReset()
    stubs.isIntegrityCheckRunning.mockReturnValue(false)
    stubs.getLaunchReadiness.mockReset()
    stubs.getLaunchReadiness.mockResolvedValue(readinessResponse())
    stubs.copyToClipboard.mockReset()
    stubs.copyToClipboard.mockResolvedValue(undefined)
    stubs.useRealGameLaunch = false
    streamStubs.flushLaunchSteps.mockReset()
    streamStubs.prefillLaunchSteps.mockReset()
    streamStubs.resetLaunchSteps.mockReset()
    streamStubs.flushLaunchSteps.mockResolvedValue(undefined)
    vi.mocked(authLogins).mockReset()
    vi.mocked(authRefresh).mockReset()
    vi.mocked(cancelLaunch).mockReset()
    vi.mocked(clearSession).mockReset()
    vi.mocked(deleteAccount).mockReset()
    vi.mocked(downloadJava).mockReset()
    vi.mocked(downloadMinecraft).mockReset()
    vi.mocked(exitLauncher).mockReset()
    vi.mocked(getGameState).mockReset()
    vi.mocked(getSessionInfo).mockReset()
    vi.mocked(initializeProject).mockReset()
    vi.mocked(loadInstallJournal).mockReset()
    vi.mocked(loadSettingsProject).mockReset()
    vi.mocked(saveCurrentProject).mockReset()
    vi.mocked(setInitialized).mockReset()
    vi.mocked(startMinecraft).mockReset()
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    vi.mocked(cancelLaunch).mockResolvedValue(true)
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    vi.mocked(getGameState).mockResolvedValue([])
    setProjectScope(useCoreStore(), 'proj')
  })

  let mountedPages: (() => void)[] = []

  afterEach(() => {
    for (const unmount of mountedPages) unmount()
    mountedPages = []
    vi.restoreAllMocks()
  })

  const setupPage = (options?: Parameters<typeof useAccountsPage>[0]): ReturnType<typeof useAccountsPage> => {
    const { result, unmount } = withSetup(() => useAccountsPage(options))
    mountedPages.push(unmount)
    return result
  }

  it('detects the offline launcher server only for online projects', () => {
    const core = useCoreStore()
    core.setProjectConfig(makeProjectConfig({ online: true }))
    const page = setupPage()

    expect(page.isServerOffline.value).toBe(false)

    useServerStore().setReachable('proj', false)
    expect(page.isServerOffline.value).toBe(true)

    core.setProjectConfig(makeProjectConfig({ online: false }))
    expect(page.isServerOffline.value).toBe(false)

    core.setProjectConfig(makeProjectConfig({ online: true }))
    core.offlineBuild = true
    expect(page.isServerOffline.value).toBe(false)
  })

  it('blocks the launch while the launcher server is offline', async () => {
    const core = useCoreStore()
    core.setProjectConfig(makeProjectConfig({ online: true }))
    useServerStore().setReachable('proj', false)
    const page = setupPage()

    await page.handleLaunch()

    expect(getGameState).not.toHaveBeenCalled()
    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useNotificationStore().message).toBe('Сервер лаунчера недоступен, запуск невозможен')
    expect(stubs.sendSystemNotification).not.toHaveBeenCalled()
  })

  it('blocks the launch while a file integrity check is running', async () => {
    const core = useCoreStore()
    core.setProjectConfig(makeProjectConfig({ online: true }))
    stubs.isIntegrityCheckRunning.mockReturnValue(true)
    const page = setupPage()

    await page.handleLaunch()

    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(getGameState).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useNotificationStore().message).toBe('Идёт проверка целостности, запуск невозможен')
  })

  it('blocks the launch while the current account already has a running game', async () => {
    useAccountsStore().session = { username: 'alice', uuid: 'uuid-alice' }
    useLaunchStore().gameUsernames = ['alice', 'bob']
    const page = setupPage()

    await page.handleLaunch()

    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useNotificationStore().message).toBe('Этот аккаунт уже в игре')
  })

  it('allows the launch while another account has a running game', async () => {
    useAccountsStore().session = { username: 'carol', uuid: 'uuid-carol' }
    useLaunchStore().gameUsernames = ['alice', 'bob']
    stubs.executeSteps.mockResolvedValueOnce(undefined)
    const page = setupPage()

    await page.handleLaunch()

    expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
    expect(useLaunchStore().isLaunching).toBe(false)
  })

  it('blocks the launch when the backend reports a session the store missed', async () => {
    const launch = useLaunchStore()
    useAccountsStore().session = { username: 'alice', uuid: 'uuid-alice' }
    vi.mocked(getGameState).mockResolvedValue(['bob', 'alice'])
    const page = setupPage()

    await page.handleLaunch()

    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(launch.gameUsernames).toEqual(['bob', 'alice'])
    expect(useNotificationStore().message).toBe('Этот аккаунт уже в игре')
  })

  it('blocks the launch when the session check fails', async () => {
    vi.mocked(getGameState).mockRejectedValue(new Error('ipc down'))
    const page = setupPage()

    await page.handleLaunch()

    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useNotificationStore().message).toBe('Не удалось проверить состояние игры, запуск заблокирован')
  })

  it('aborts the launch when the user leaves to the accounts view during the session check', async () => {
    let resolveState: (usernames: string[]) => void = () => {}
    vi.mocked(getGameState).mockImplementationOnce(
      () =>
        new Promise<string[]>((resolve) => {
          resolveState = resolve
        }),
    )
    const page = setupPage()

    const pending = page.handleLaunch()
    await vi.waitFor(() => expect(getGameState).toHaveBeenCalledTimes(1))
    await page.goToAccounts()
    resolveState([])
    await pending

    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useNotificationStore().message).toBe('')
  })

  it('re-checks the active username after the session check resolves', async () => {
    useAccountsStore().session = { username: 'alice', uuid: 'uuid-alice' }
    let resolveState: (usernames: string[]) => void = () => {}
    vi.mocked(getGameState).mockImplementationOnce(
      () =>
        new Promise<string[]>((resolve) => {
          resolveState = resolve
        }),
    )
    stubs.executeSteps.mockResolvedValueOnce(undefined)
    const page = setupPage()

    const pending = page.handleLaunch()
    await vi.waitFor(() => expect(getGameState).toHaveBeenCalledTimes(1))
    useAccountsStore().session = { username: 'bob', uuid: 'uuid-bob' }
    resolveState(['alice'])
    await pending

    expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
  })

  it('applies the fresh session list even when the launch proceeds', async () => {
    useLaunchStore().gameUsernames = ['ghost']
    vi.mocked(getGameState).mockResolvedValue(['carol'])
    stubs.executeSteps.mockResolvedValueOnce(undefined)
    const page = setupPage()

    await page.handleLaunch()

    expect(useLaunchStore().gameUsernames).toEqual(['carol'])
    expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
  })

  it('returns to the accounts view and restores the session screen on the next launch', async () => {
    const launch = useLaunchStore()
    launch.gameUsernames = ['alice']
    const page = setupPage()

    await page.dismissSessionView()
    expect(page.sessionViewDismissed.value).toBe(true)
    expect(launch.sessionViewDismissed).toBe(true)

    launch.gameUsernames = []
    stubs.executeSteps.mockResolvedValueOnce(undefined)
    await page.handleLaunch()

    expect(page.sessionViewDismissed.value).toBe(false)
  })

  it('re-syncs the ghost session when leaving the session screen', async () => {
    const launch = useLaunchStore()
    launch.gameUsernames = ['alice']
    vi.mocked(getGameState).mockResolvedValue([])
    const page = setupPage()

    await page.dismissSessionView()

    expect(launch.gameUsernames).toEqual([])
    expect(launch.sessionViewDismissed).toBe(true)
  })

  it('keeps the running session when the backend confirms it after dismissing', async () => {
    const launch = useLaunchStore()
    launch.gameUsernames = ['alice']
    vi.mocked(getGameState).mockResolvedValue(['alice'])
    const page = setupPage()

    await page.dismissSessionView()

    expect(launch.gameUsernames).toEqual(['alice'])
  })

  it('blocks the launch while a project switch is in flight', async () => {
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
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    const projectSwitch = useProjectSwitch()
    const pendingSwitch = projectSwitch.selectProject('beta')
    await vi.waitFor(() => expect(projectSwitch.isSwitching.value).toBe(true))

    const page = setupPage()
    await page.handleLaunch()

    expect(stubs.executeSteps).not.toHaveBeenCalled()
    expect(getGameState).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useNotificationStore().message).toBe('Идёт переключение проекта, запуск невозможен')

    releaseSwitch()
    await pendingSwitch
  })

  it('runs the launch pipeline and clears the launching flag', async () => {
    let releaseSteps: () => void = () => {}
    stubs.executeSteps.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseSteps = resolve
        }),
    )
    const page = setupPage()

    const pending = page.handleLaunch()
    await vi.waitFor(() => expect(useLaunchStore().isLaunching).toBe(true))
    releaseSteps()
    await pending

    expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useLaunchStore().isCancelPending).toBe(false)
    expect(useLaunchStore().loginError).toBe('')
  })

  it('surfaces the pipeline failure through the login error', async () => {
    stubs.executeSteps.mockRejectedValue(new Error('java missing'))
    const page = setupPage()

    await page.handleLaunch()

    expect(useLaunchStore().loginError).toBe('java missing')
    expect(useLaunchStore().isLaunching).toBe(false)
  })

  it('copies the cleaned launch error with its line breaks', async () => {
    const launch = useLaunchStore()
    launch.loginError = 'Не удалось запустить игру: Игра завершилась\n\x1B[33m[11:14:32.259] [main/WARN] could not be read.\x1B[0m\nвторая строка'
    const page = setupPage()

    await page.copyError()

    expect(stubs.copyToClipboard).toHaveBeenCalledWith(
      'Не удалось запустить игру: Игра завершилась\n[11:14:32.259] [main/WARN] could not be read.\nвторая строка',
    )
    expect(useNotificationStore().message).toBe('Ошибка скопирована')
  })

  it('prefers the account selection error and reports clipboard failures', async () => {
    stubs.copyToClipboard.mockRejectedValue(new Error('denied'))
    const accounts = useAccountsStore()
    accounts.errorMessage = 'Нет сохранённых учётных данных'
    useLaunchStore().loginError = 'launch error'
    const page = setupPage()

    await page.copyError()

    expect(stubs.copyToClipboard).toHaveBeenCalledWith('Нет сохранённых учётных данных')
    expect(useNotificationStore().message).toBe('Не удалось скопировать ошибку')
    expect(console.error).toHaveBeenCalledWith('Не удалось скопировать ошибку', expect.anything())
  })

  it('does not copy when there is no error', async () => {
    const page = setupPage()

    await page.copyError()

    expect(stubs.copyToClipboard).not.toHaveBeenCalled()
  })

  it('ignores a parallel second launch while the session check is pending', async () => {
    const resolveSessionChecks: ((usernames: string[]) => void)[] = []
    vi.mocked(getGameState).mockImplementation(
      () =>
        new Promise<string[]>((resolve) => {
          resolveSessionChecks.push(resolve)
        }),
    )
    const page = setupPage()

    const first = page.handleLaunch()
    const second = page.handleLaunch()
    for (const resolve of resolveSessionChecks) resolve([])
    await Promise.all([first, second])

    expect(getGameState).toHaveBeenCalledTimes(2)
    expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
    expect(useLaunchStore().isLaunching).toBe(false)
  })

  it('ignores a repeated launch while one is running', async () => {
    let releaseSteps: () => void = () => {}
    stubs.executeSteps.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseSteps = resolve
        }),
    )
    const page = setupPage()

    const first = page.handleLaunch()
    await vi.waitFor(() => expect(useLaunchStore().isLaunching).toBe(true))
    await page.handleLaunch()

    expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
    releaseSteps()
    await first
  })

  it('keeps the selected account and session after cancelling the launch', async () => {
    let releaseSteps: () => void = () => {}
    stubs.executeSteps.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseSteps = resolve
        }),
    )
    const accounts = useAccountsStore()
    accounts.session = { uuid: 'u-1', username: 'alice' }
    accounts.selectedUsername = 'alice'
    const page = setupPage()

    const pending = page.handleLaunch()
    await vi.waitFor(() => expect(useLaunchStore().isLaunching).toBe(true))
    await page.goToAccounts()
    expect(useLaunchStore().isCancelPending).toBe(true)
    expect(cancelLaunch).toHaveBeenCalledTimes(1)

    releaseSteps()
    await pending

    expect(clearSession).not.toHaveBeenCalled()
    expect(useLaunchStore().isLaunching).toBe(false)
    expect(useLaunchStore().isCancelPending).toBe(false)
    expect(useLaunchStore().loginError).toBe('')
    expect(accounts.showAuthForm).toBe(false)
    expect(accounts.isLoggedIn).toBe(true)
    expect(accounts.selectedUsername).toBe('alice')
    expect(accounts.currentUsername).toBe('alice')
  })

  describe('with the real launch pipeline', () => {
    it('keeps the running game session when the cancel lands during install finalization', async () => {
      stubs.useRealGameLaunch = true
      vi.mocked(initializeProject).mockResolvedValue(
        makeProjectConfig({ online: false, initialized: false }),
      )
      vi.mocked(loadInstallJournal).mockResolvedValue([])
      let releaseInitialized: (config: ProjectConfig) => void = () => {}
      vi.mocked(setInitialized).mockImplementation(
        () =>
          new Promise<ProjectConfig>((resolve) => {
            releaseInitialized = resolve
          }),
      )
      const page = setupPage()

      const pending = page.handleLaunch()
      await vi.waitFor(() => expect(setInitialized).toHaveBeenCalledTimes(1))
      await page.goToAccounts()
      expect(useLaunchStore().isCancelPending).toBe(false)
      expect(clearSession).not.toHaveBeenCalled()

      releaseInitialized(makeProjectConfig({ online: false, initialized: true }))
      await pending

      expect(startMinecraft).toHaveBeenCalledTimes(1)
      expect(clearSession).not.toHaveBeenCalled()
      expect(useLaunchStore().isLaunching).toBe(false)
      expect(useLaunchStore().isLaunchCommitted).toBe(true)
      expect(useCoreStore().projectConfig?.initialized).toBe(true)
    })

    it('keeps the running game session when the cancel lands during the step flush', async () => {
      stubs.useRealGameLaunch = true
      vi.mocked(initializeProject).mockResolvedValue(
        makeProjectConfig({ online: false, initialized: true }),
      )
      let releaseFlush: () => void = () => {}
      streamStubs.flushLaunchSteps.mockImplementationOnce(
        () =>
          new Promise<void>((resolve) => {
            releaseFlush = resolve
          }),
      )
      const page = setupPage()

      const pending = page.handleLaunch()
      await vi.waitFor(() => expect(streamStubs.flushLaunchSteps).toHaveBeenCalledTimes(1))
      await page.goToAccounts()
      expect(useLaunchStore().isCancelPending).toBe(false)

      releaseFlush()
      await pending

      expect(startMinecraft).toHaveBeenCalledTimes(1)
      expect(clearSession).not.toHaveBeenCalled()
      expect(useLaunchStore().isLaunching).toBe(false)
    })

    it('keeps the session when the launch completes after a cancel during the process start', async () => {
      stubs.useRealGameLaunch = true
      vi.mocked(initializeProject).mockResolvedValue(
        makeProjectConfig({ online: false, initialized: true }),
      )
      let releaseStart: () => void = () => {}
      vi.mocked(startMinecraft).mockImplementation(
        () =>
          new Promise<void>((resolve) => {
            releaseStart = resolve
          }),
      )
      const page = setupPage()

      const pending = page.handleLaunch()
      await vi.waitFor(() => expect(startMinecraft).toHaveBeenCalledTimes(1))
      await page.goToAccounts()
      expect(useLaunchStore().isCancelPending).toBe(true)

      releaseStart()
      await pending

      expect(clearSession).not.toHaveBeenCalled()
      expect(useLaunchStore().isCancelPending).toBe(false)
      expect(useLaunchStore().isLaunching).toBe(false)
    })

    it('finalizes the cancellation before the game process starts', async () => {
      stubs.useRealGameLaunch = true
      vi.mocked(initializeProject).mockResolvedValue(
        makeProjectConfig({ online: false, initialized: false }),
      )
      vi.mocked(loadInstallJournal).mockResolvedValue([])
      let releaseJava: () => void = () => {}
      vi.mocked(downloadJava).mockImplementation(
        () =>
          new Promise<void>((resolve) => {
            releaseJava = resolve
          }),
      )
      useAccountsStore().selectedUsername = 'alice'
      const page = setupPage()

      const pending = page.handleLaunch()
      await vi.waitFor(() => expect(downloadJava).toHaveBeenCalledTimes(1))
      await page.goToAccounts()
      expect(useLaunchStore().isCancelPending).toBe(true)

      releaseJava()
      await pending

      expect(startMinecraft).not.toHaveBeenCalled()
      expect(clearSession).not.toHaveBeenCalled()
      expect(useLaunchStore().isLaunching).toBe(false)
      expect(useAccountsStore().showAuthForm).toBe(false)
      expect(useAccountsStore().selectedUsername).toBe('alice')
    })
  })

  it('keeps the pending cancel and reports a failing backend cancel request', async () => {
    let releaseSteps: () => void = () => {}
    stubs.executeSteps.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseSteps = resolve
        }),
    )
    vi.mocked(cancelLaunch).mockRejectedValueOnce(new Error('ipc down'))
    const page = setupPage()

    const pending = page.handleLaunch()
    await vi.waitFor(() => expect(useLaunchStore().isLaunching).toBe(true))
    await page.goToAccounts()

    expect(useLaunchStore().isCancelPending).toBe(true)
    expect(console.error).toHaveBeenCalledWith('Не удалось отменить запуск', expect.anything())

    releaseSteps()
    await pending
    expect(useLaunchStore().isLaunching).toBe(false)
  })

  it('cancels an interrupted launch on the backend before finalizing', async () => {
    const launch = useLaunchStore()
    launch.markInterrupted()
    const page = setupPage()

    await page.goToAccounts()

    expect(cancelLaunch).toHaveBeenCalledTimes(1)
    expect(launch.isLaunching).toBe(false)
    expect(streamStubs.resetLaunchSteps).toHaveBeenCalledTimes(1)
    expect(useAccountsStore().selectedUsername).toBe('')
  })

  it('shows the auth form instead of cancelling an idle page', async () => {
    const accounts = useAccountsStore()
    accounts.showAuthForm = true
    accounts.loginFormData.password = 'secret'
    const page = setupPage()

    await page.goToAccounts()

    expect(accounts.showAuthForm).toBe(false)
    expect(accounts.loginFormData.password).toBe('')
    expect(clearSession).not.toHaveBeenCalled()
  })

  it('TC-52: deletes the account after confirmation and clears the active session', async () => {
    const accountsStore = useAccountsStore()
    accountsStore.setLogins('proj', ['alice', 'bob'])
    accountsStore.session = { uuid: 'u-1', username: 'alice' }
    vi.mocked(deleteAccount).mockResolvedValue(undefined)
    vi.mocked(clearSession).mockResolvedValue(undefined)
    vi.mocked(authLogins).mockResolvedValue(['bob'])
    const page = setupPage()

    const pending = page.handleDeleteAccount('alice')
    expect(useNotificationStore().popupTone).toBe('danger')
    useNotificationStore().resolvePopup(true)
    await pending

    expect(deleteAccount).toHaveBeenCalledWith('proj', 'alice')
    expect(clearSession).toHaveBeenCalledTimes(1)
    expect(accountsStore.session).toBeNull()
    expect(accountsStore.isLoggedIn).toBe(false)
    expect(useAccountsStore().selectedUsername).toBe('')
    expect(accountsStore.logins).toEqual(['bob'])
    expect(useNotificationStore().message).toBe('Аккаунт удалён')
  })

  it('keeps the switched project session when the project changes while the deletion is in flight', async () => {
    const core = useCoreStore()
    const accountsStore = useAccountsStore()
    accountsStore.session = { uuid: 'u-old', username: 'alice' }
    accountsStore.selectedUsername = 'alice'
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    let switchDuringDelete: () => void = () => {}
    vi.mocked(deleteAccount).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          switchDuringDelete = (): void => {
            setProjectScope(core, 'beta')
            accountsStore.session = { uuid: 'u-new', username: 'alice' }
            resolve()
          }
        }),
    )
    const page = setupPage()

    const pending = page.handleDeleteAccount('alice')
    useNotificationStore().resolvePopup(true)
    await vi.waitFor(() => expect(deleteAccount).toHaveBeenCalledTimes(1))
    const loginsCallsBefore = vi.mocked(authLogins).mock.calls.length
    switchDuringDelete()
    await pending

    expect(deleteAccount).toHaveBeenCalledWith('proj', 'alice')
    expect(clearSession).not.toHaveBeenCalled()
    expect(accountsStore.session).toEqual({ uuid: 'u-new', username: 'alice' })
    expect(accountsStore.isLoggedIn).toBe(true)
    expect(accountsStore.selectedUsername).toBe('alice')
    expect(vi.mocked(authLogins).mock.calls.length).toBe(loginsCallsBefore)
    expect(useNotificationStore().message).toBe('')
  })

  it('keeps the account when the confirmation is declined', async () => {
    const page = setupPage()

    const pending = page.handleDeleteAccount('alice')
    useNotificationStore().resolvePopup(false)
    await pending

    expect(deleteAccount).not.toHaveBeenCalled()
  })

  it('shows the deletion error', async () => {
    vi.mocked(deleteAccount).mockRejectedValue(new Error('account busy'))
    const page = setupPage()

    const pending = page.handleDeleteAccount('alice')
    useNotificationStore().resolvePopup(true)
    await pending

    expect(useNotificationStore().message).toBe('account busy')
  })

  it('derives the scene username with the session priority', () => {
    const accounts = useAccountsStore()
    accounts.setLogins('proj', ['alice', 'bob'])
    const page = setupPage()

    expect(page.sceneUsername.value).toBe('alice')

    accounts.selectedUsername = 'bob'
    expect(page.sceneUsername.value).toBe('bob')

    accounts.session = { uuid: 'u-1', username: 'carol' }
    expect(page.sceneUsername.value).toBe('carol')
  })

  it('shows the auth form for a fresh project without accounts', async () => {
    const page = setupPage()
    await vi.waitFor(() => expect(useAccountsStore().isLoginsLoading).toBe(false))

    expect(page.showAuth.value).toBe(true)

    useAccountsStore().setLogins('proj', ['alice'])
    expect(page.showAuth.value).toBe(false)
    expect(page.showBack.value).toBe(true)
  })

  describe('readiness', () => {
    it('TC-46: checks the launch readiness on mount and again after a project switch', async () => {
      const core = useCoreStore()
      setProjectNames(core, ['proj', 'beta'])
      setupPage()
      await vi.waitFor(() => expect(stubs.getLaunchReadiness).toHaveBeenCalledTimes(1))

      core.applyProjectSwitch('beta', makeProjectConfig({ projectName: 'beta' }))

      await vi.waitFor(() => expect(stubs.getLaunchReadiness).toHaveBeenCalledTimes(2))
    })

    it('TC-46: fills the ring nodes from the answer and stands in checking during the call', async () => {
      let resolveReadiness: (value: ReadinessResponse) => void = () => {}
      stubs.getLaunchReadiness.mockImplementation(
        () =>
          new Promise<ReadinessResponse>((resolve) => {
            resolveReadiness = resolve
          }),
      )
      const page = setupPage()
      await vi.waitFor(() => expect(stubs.getLaunchReadiness).toHaveBeenCalledTimes(1))

      expect(ringNode(page, 'java')?.state).toBe('checking')
      expect(ringNode(page, 'files')?.state).toBe('checking')
      expect(ringNode(page, 'mods')?.state).toBe('checking')

      resolveReadiness(readinessResponse({ files: { state: 'not_ready', reason: 'Файлы не установлены' } }))

      await vi.waitFor(() => expect(ringNode(page, 'files')?.state).toBe('not_ready'))
      expect(ringNode(page, 'files')).toMatchObject({ state: 'not_ready', reason: 'Файлы не установлены' })
      expect(ringNode(page, 'java')?.state).toBe('ready')
      expect(ringNode(page, 'mods')?.state).toBe('not_needed')
    })

    it('maps an IPC call failure to error nodes with the call reason instead of endless checking', async () => {
      stubs.getLaunchReadiness.mockRejectedValue(new Error('IPC недоступен'))
      const page = setupPage()

      await vi.waitFor(() => expect(ringNode(page, 'java')?.state).toBe('error'))
      expect(ringNode(page, 'java')).toMatchObject({ state: 'error', reason: 'IPC недоступен' })
      expect(ringNode(page, 'files')).toMatchObject({ state: 'error', reason: 'IPC недоступен' })
      expect(ringNode(page, 'mods')).toMatchObject({ state: 'error', reason: 'IPC недоступен' })
    })

    it('does not start readiness checks when the page disables readiness', async () => {
      setupPage({ withReadiness: false })
      await Promise.resolve()
      await Promise.resolve()
      expect(stubs.getLaunchReadiness).not.toHaveBeenCalled()
    })

    it('TC-47: shows the first run before installation without blocking the launch', async () => {
      stubs.getLaunchReadiness.mockResolvedValue(
        readinessResponse({
          java: { state: 'ready', reason: null },
          files: { state: 'not_ready', reason: 'Файлы не установлены' },
          mods: { state: 'not_needed', reason: null },
        }),
      )
      stubs.executeSteps.mockResolvedValueOnce(undefined)
      const page = setupPage()

      await vi.waitFor(() => expect(ringNode(page, 'files')?.state).toBe('not_ready'))

      expect(ringNode(page, 'files')?.reason).toBe('Файлы не установлены')
      expect(ringNode(page, 'files')?.action).toBe('project-settings')
      expect(ringNode(page, 'java')?.state).toBe('ready')
      expect(ringNode(page, 'mods')?.state).toBe('not_needed')

      await page.handleLaunch()

      expect(stubs.executeSteps).toHaveBeenCalledTimes(1)
    })
  })
})
