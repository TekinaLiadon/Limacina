import { computed, ref } from 'vue'
import {
  useCoreStore,
  useNotificationStore,
  useAccountsStore,
  useLaunchStore,
  useServerStore,
  AUTH_LOGIN_TAB,
} from '@/05-entities'
import { useAccounts } from '@/04-features/accounts/useAccounts'
import { resyncGameSession } from '@/04-features/game-session/useGameSession'
import { useGameLaunch } from '@/04-features/game-launch/useGameLaunch'
import { useLaunchStepsStream } from '@/04-features/game-launch/useLaunchStepsStream'
import { isIntegrityCheckRunning } from '@/04-features/integrity-check/useIntegrityCheck'
import { useProjectSwitch } from '@/04-features/project-switch/useProjectSwitch'
import { useReadiness, type ReadinessNodes } from '@/04-features/readiness/useReadiness'
import { cancelLaunch, deleteAccount, getErrorMessage, getGameState } from '@/06-shared/api'
import {
  buildReadiness,
  captureProjectScope,
  copyToClipboard,
  reportError,
  storeBinding,
  stripAnsi,
  useAsyncAction,
  type Readiness,
  type ReadinessInput,
  type ReadinessNode,
} from '@/06-shared'

import { finalizeSession } from './finalizeSession'
import { useBannerCharacter, type BannerCharacterSource } from './useBannerCharacter'

type ReadinessUiState = ReadinessInput['server']

export interface AccountsPageOptions {
  withCharacter?: boolean
  withReadiness?: boolean
  autoInit?: boolean | undefined
}

export function useAccountsPage(options: AccountsPageOptions = {}) {
  const coreStore = useCoreStore()
  const notificationStore = useNotificationStore()
  const store = useAccountsStore()
  const launch = useLaunchStore()
  const serverStore = useServerStore()

  const {
    isLoading,
    errorMessage,
    logins,
    selectedUsername,
    handleSelect,
    loadAccounts,
  } = useAccounts({ autoInit: options.autoInit })

  const {
    launchSteps,
    activeProgress,
    executeSteps,
  } = useGameLaunch()

  const { resetLaunchSteps } = useLaunchStepsStream()
  const { isSwitching } = useProjectSwitch()

  const isServerOffline = computed((): boolean =>
    coreStore.isServerBuild && coreStore.isOnlineProject && serverStore.isServerReachable === false
  )

  const readinessApi = options.withReadiness === false ? null : useReadiness()
  const readinessNodes = readinessApi?.nodes ?? ref<ReadinessNodes | null>(null)
  const isReadinessChecking = readinessApi?.isChecking ?? ref<boolean>(false)
  const readinessErrorMessage = readinessApi?.errorMessage ?? ref<string>('')

  const readinessNodeState = (node: ReadinessNode | undefined): ReadinessUiState => {
    if (isReadinessChecking.value) return 'checking'
    if (node !== undefined) return node.state
    return readinessErrorMessage.value !== '' ? 'error' : 'checking'
  }

  const readinessServerState = computed((): ReadinessUiState => {
    if (!coreStore.isServerBuild || coreStore.isOfflineProject) return 'not_needed'
    if (isServerOffline.value) return 'not_ready'
    if (serverStore.isServerReachable === true) return 'ready'
    return 'checking'
  })

  const readinessModsState = computed((): ReadinessUiState => {
    const isModlessSingleProfile = coreStore.isOfflineProject && coreStore.projectConfig?.modLoader === 'vanilla'
    if (isModlessSingleProfile) return 'not_needed'
    return readinessNodeState(readinessNodes.value?.mods)
  })

  const readiness = computed((): Readiness => buildReadiness({
    server: readinessServerState.value,
    java: readinessNodeState(readinessNodes.value?.java),
    files: readinessNodeState(readinessNodes.value?.files),
    mods: readinessModsState.value,
    reasons: {
      server: isServerOffline.value ? 'Сервер недоступен' : '',
      java: readinessNodes.value?.java.reason ?? readinessErrorMessage.value,
      files: readinessNodes.value?.files.reason ?? readinessErrorMessage.value,
      mods: readinessNodes.value?.mods.reason ?? readinessErrorMessage.value,
    },
    players: serverStore.serverStatus?.online ?? null,
  }))

  const handleLaunch = async (): Promise<void> => {
    if (launch.isLaunching) return
    const activeUsername = store.session?.username ?? null
    if (activeUsername !== null && launch.gameUsernames.includes(activeUsername)) {
      notificationStore.show('Этот аккаунт уже в игре')
      return
    }
    if (isServerOffline.value) {
      notificationStore.show('Сервер лаунчера недоступен, запуск невозможен')
      return
    }
    if (isIntegrityCheckRunning()) {
      notificationStore.show('Идёт проверка целостности, запуск невозможен')
      return
    }
    if (isSwitching.value) {
      notificationStore.show('Идёт переключение проекта, запуск невозможен')
      return
    }
    const sessionCheckGeneration = launch.launchGeneration
    try {
      const usernames = await getGameState()
      if (!launch.isCurrent(sessionCheckGeneration) || isSwitching.value) return
      launch.setGameSessions(usernames)
      const sessionUsername = store.session?.username ?? null
      if (sessionUsername !== null && usernames.includes(sessionUsername)) {
        notificationStore.show('Этот аккаунт уже в игре')
        return
      }
    } catch (e: unknown) {
      reportError('Не удалось проверить состояние игровой сессии', e)
      notificationStore.show('Не удалось проверить состояние игры, запуск заблокирован')
      return
    }

    const launchGeneration = launch.beginLaunch()
    try {
      await executeSteps(() => !launch.isCurrent(launchGeneration))
    } catch (e: unknown) {
      launch.reportFailure(launchGeneration, getErrorMessage(e))
    } finally {
      if (launch.isCurrent(launchGeneration)) {
        launch.finishLaunch()
      } else if (launch.isCancelPending) {
        await finalizeCancel()
      }
    }
  }

  const hasAccounts = computed((): boolean => logins.value.length > 0)
  const isLaunching = computed((): boolean => launch.isLaunching)
  const loginsError = computed((): string => store.loginsError)
  const showAuth = computed((): boolean =>
    !launch.isLaunching
    && !store.isLoginsLoading
    && (store.showAuthForm || (!hasAccounts.value && !store.isLoggedIn && !loginsError.value)),
  )
  const showBack = computed((): boolean => hasAccounts.value || store.isLoggedIn)

  const launchInterrupted = computed((): boolean => launch.launchInterrupted)
  const isCancelPending = computed((): boolean => launch.isCancelPending)
  const sessionViewDismissed = computed((): boolean => launch.sessionViewDismissed)

  const dismissSessionView = async (): Promise<void> => {
    launch.sessionViewDismissed = true
    await resyncGameSession()
  }

  const showLoginForm = (): void => {
    store.showAuthForm = true
    store.activeSubTab = AUTH_LOGIN_TAB
  }

  const finalizeCancel = async (): Promise<void> => {
    resetLaunchSteps()
    launch.cancelLaunch()
    store.closeAuthForm()
  }

  const goToAccounts = async (): Promise<void> => {
    launch.invalidateGeneration()
    if (launch.isLaunchCommitted) {
      store.closeAuthForm()
      return
    }
    if (launch.isLaunching && !launch.launchInterrupted) {
      launch.setCancelPending(true)
      try {
        await cancelLaunch()
      } catch (e: unknown) {
        reportError('Не удалось отменить запуск', e)
      }
      return
    }
    if (launch.isLaunching || launch.launchInterrupted) {
      try {
        await cancelLaunch()
      } catch (e: unknown) {
        reportError('Не удалось отменить запуск', e)
      }
      await finalizeCancel()
      return
    }
    store.closeAuthForm()
  }

  const activeSubTab = storeBinding(store, 'activeSubTab')
  const loginError = computed((): string => launch.loginError)

  const copyError = async (): Promise<void> => {
    const message = stripAnsi(errorMessage.value || launch.loginError)
    if (message === '') return
    try {
      await copyToClipboard(message)
      notificationStore.show('Ошибка скопирована')
    } catch (e: unknown) {
      reportError('Не удалось скопировать ошибку', e)
      notificationStore.show('Не удалось скопировать ошибку')
    }
  }

  const sceneUsername = computed((): string => store.currentUsername)

  const character = options.withCharacter
    ? useBannerCharacter(sceneUsername, computed((): boolean => coreStore.isOfflineProject))
    : null
  const characterSource = character?.source ?? ref<BannerCharacterSource | null>(null)
  const isCharacterLoading = character?.isLoading ?? ref<boolean>(false)

  const deleteAccountAction = useAsyncAction((e: unknown): void => {
    reportError('Не удалось удалить аккаунт', e)
    notificationStore.show(getErrorMessage(e))
  })

  const handleDeleteAccount = async (username: string): Promise<void> => {
    const confirmed = await notificationStore.confirm(`Вы хотите удалить аккаунт ${username}?`, { tone: 'danger' })
    if (!confirmed) return

    const scope = captureProjectScope((): string => coreStore.currentProject)
    await deleteAccountAction.run(async () => {
      await deleteAccount(scope.project, username)
      if (!scope.isCurrent()) return
      if (store.session?.username === username) {
        await finalizeSession()
        store.selectedUsername = ''
      }
      await loadAccounts()
      notificationStore.show('Аккаунт удалён')
    })
  }

  return {
    isLoading,
    errorMessage,
    logins,
    loginsError,
    loadAccounts,
    selectedUsername,
    handleSelect,
    isLaunching,
    showAuth,
    activeSubTab,
    launchSteps,
    activeProgress,
    launchInterrupted,
    loginError,
    copyError,
    sceneUsername,
    characterSource,
    isCharacterLoading,
    readiness,
    isCancelPending,
    isServerOffline,
    sessionViewDismissed,
    dismissSessionView,
    handleLaunch,
    showLoginForm,
    goToAccounts,
    handleDeleteAccount,
    showBack,
  }
}
