import { onMounted, watch } from 'vue'
import { useCoreStore, useNotificationStore, useAccountsStore, useLaunchStore, AUTH_LOGIN_TAB } from '@/05-entities'
import { authRefresh, deleteAccount, getCommandError, getErrorMessage, getSessionInfo, AUTH_NO_SAVED_CREDENTIALS_CODE } from '@/06-shared/api'
import { captureProjectScope, refreshSession, reportError, storeBinding, useAsyncAction } from '@/06-shared'
import { useAccountsList } from './useAccountsList'
import { finalizeSession } from './finalizeSession'

export interface AccountsOptions {
  autoInit?: boolean | undefined
}

export function useAccounts(options: AccountsOptions = {}) {
  const coreStore = useCoreStore()
  const notification = useNotificationStore()
  const store = useAccountsStore()
  const launch = useLaunchStore()
  const { logins, loadAccounts } = useAccountsList()

  const isLoading = storeBinding(store, 'isLoading')
  const errorMessage = storeBinding(store, 'errorMessage')
  const selectedUsername = storeBinding(store, 'selectedUsername')

  const checkSession = async (): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    await refreshSession(scope, store.applySession, 'Не удалось проверить сессию')
  }

  const restoreSession = async (username: string): Promise<void> => {
    if (username === '' || store.session?.username === username) return
    const scope = captureProjectScope((): string => coreStore.currentProject)
    if (!scope.project) return
    try {
      await authRefresh(scope.project, username)
      if (!scope.isCurrent()) return
      const session = await getSessionInfo()
      if (!scope.isCurrent()) return
      if (session !== null) {
        store.applySession(session)
        return
      }
      store.clearSessionState()
    } catch (e: unknown) {
      if (!scope.isCurrent()) return
      reportError('Не удалось восстановить сессию аккаунта', e)
      store.clearSessionState()
    }
  }

  const init = async (): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    await Promise.all([loadAccounts(), checkSession()])
    if (!scope.isCurrent() || store.isLoggedIn) return
    await restoreSession(store.currentUsername)
  }

  const handleSelect = async (username: string): Promise<void> => {
    if (isLoading.value) return
    launch.clearLoginError()
    isLoading.value = true
    errorMessage.value = ''
    const scope = captureProjectScope((): string => coreStore.currentProject)
    const previousUsername = selectedUsername.value
    selectedUsername.value = username

    try {
      await authRefresh(scope.project, username)
      try {
        const session = await getSessionInfo()
        if (!scope.isCurrent()) return
        if (session) store.applySession(session)
      } catch (e: unknown) {
        if (!scope.isCurrent()) return
        reportError('Не удалось загрузить сессию аккаунта', e)
        store.clearSessionState()
        errorMessage.value = getErrorMessage(e)
      }
    } catch (e: unknown) {
      if (!scope.isCurrent()) return
      reportError('Не удалось выбрать аккаунт', e)
      selectedUsername.value = previousUsername
      errorMessage.value = getErrorMessage(e)
      if (getCommandError(e).code === AUTH_NO_SAVED_CREDENTIALS_CODE) {
        store.showAuthForm = true
        store.activeSubTab = AUTH_LOGIN_TAB
        store.loginFormData.username = username
        store.authError = errorMessage.value
      }
    } finally {
      if (scope.isCurrent()) isLoading.value = false
    }
  }

  const showLoginForm = (): void => {
    store.showAuthForm = true
    store.activeSubTab = AUTH_LOGIN_TAB
  }

  const deleteAccountAction = useAsyncAction((e: unknown): void => {
    reportError('Не удалось удалить аккаунт', e)
    notification.show(getErrorMessage(e))
  })

  const handleDeleteAccount = async (username: string): Promise<void> => {
    const confirmed = await notification.confirm(`Вы хотите удалить аккаунт ${username}?`, { tone: 'danger' })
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
      notification.show('Аккаунт удалён')
    })
  }

  if (options.autoInit !== false) {
    onMounted(() => {
      void init()
    })
    watch(
      (): string => coreStore.currentProject,
      (nextProject: string, previousProject: string): void => {
        if (nextProject === previousProject || nextProject === '') return
        void restoreSession(store.currentUsername)
      },
    )
  }

  return {
    isLoading,
    errorMessage,
    logins,
    selectedUsername,
    handleSelect,
    loadAccounts,
    showLoginForm,
    handleDeleteAccount,
  }
}
