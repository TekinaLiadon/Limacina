import { computed } from 'vue'
import {
  useCoreStore,
  useNotificationStore,
  useAccountsStore,
  useLaunchStore,
  useServerStore,
} from '@/05-entities'
import { useAccounts } from '@/04-features/accounts/useAccounts'
import { resyncGameSession } from '@/04-features/game-session/useGameSession'
import { useGameLaunch } from '@/04-features/game-launch/useGameLaunch'
import { useLaunchStepsStream } from '@/04-features/game-launch/useLaunchStepsStream'
import { isIntegrityCheckRunning } from '@/04-features/integrity-check/useIntegrityCheck'
import { useProjectSwitch } from '@/04-features/project-switch/useProjectSwitch'
import { useReadiness } from '@/04-features/readiness/useReadiness'
import { buildReadinessModel } from '@/04-features/readiness/readinessModel'
import { cancelLaunch, getErrorMessage } from '@/06-shared/api'
import {
  copyToClipboard,
  reportError,
  storeBinding,
  stripAnsi,
  type Readiness,
} from '@/06-shared'

import { useBannerCharacter } from './useBannerCharacter'

export interface AccountsPageOptions {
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
  const readinessApi = useReadiness()

  const readiness = computed((): Readiness => buildReadinessModel({
    isServerBuild: coreStore.isServerBuild,
    isOfflineProject: coreStore.isOfflineProject,
    isServerOffline: serverStore.isCurrentServerOffline,
    isServerReachable: serverStore.isServerReachable,
    serverStatus: serverStore.serverStatus,
    projectConfig: coreStore.projectConfig,
    nodes: readinessApi.nodes.value,
    isChecking: readinessApi.isChecking.value,
    errorMessage: readinessApi.errorMessage.value,
  }))

  const handleLaunch = async (): Promise<void> => {
    if (launch.isLaunching) return
    const activeUsername = store.session?.username ?? null
    if (activeUsername !== null && launch.gameUsernames.includes(activeUsername)) {
      notificationStore.show('Этот аккаунт уже в игре')
      return
    }
    if (serverStore.isCurrentServerOffline) {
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
    const isSessionChecked = await resyncGameSession()
    if (!launch.isCurrent(sessionCheckGeneration) || isSwitching.value) return
    if (!isSessionChecked) {
      notificationStore.show('Не удалось проверить состояние игры, запуск заблокирован')
      return
    }
    const sessionUsername = store.session?.username ?? null
    if (sessionUsername !== null && launch.gameUsernames.includes(sessionUsername)) {
      notificationStore.show('Этот аккаунт уже в игре')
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
    const isActive = launch.isLaunching || launch.launchInterrupted
    if (!isActive) {
      store.closeAuthForm()
      return
    }
    const shouldFinalize = !launch.isLaunching || launch.launchInterrupted
    if (!shouldFinalize) launch.setCancelPending(true)
    try {
      await cancelLaunch()
    } catch (e: unknown) {
      reportError('Не удалось отменить запуск', e)
    }
    if (shouldFinalize) await finalizeCancel()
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
  const character = useBannerCharacter(sceneUsername, computed((): boolean => coreStore.isOfflineProject))
  const characterSource = character.source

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
    readiness,
    isCancelPending,
    sessionViewDismissed,
    dismissSessionView,
    handleLaunch,
    goToAccounts,
    showBack,
  }
}
