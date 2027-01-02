import { computed, onMounted } from 'vue'
import {
  useCoreStore,
  useNotificationStore,
  useAccountsStore,
  MIN_LOGIN_LENGTH,
  MIN_PASSWORD_LENGTH,
  isPasswordConfirmed,
  minLengthHint,
  AUTH_LOGIN_TAB,
} from '@/05-entities'
import { authLogin, authRegister, getErrorMessage } from '@/06-shared/api'
import { captureProjectScope, refreshSession, reportError, storeBinding } from '@/06-shared'
import { useAccountsList } from './useAccountsList'

export function useAuth() {
  const coreStore = useCoreStore()
  const notification = useNotificationStore()
  const store = useAccountsStore()
  const { logins, loadAccounts } = useAccountsList()

  const isLoading = storeBinding(store, 'authLoading')
  const errorMessage = storeBinding(store, 'authError')

  const loginFormData = storeBinding(store, 'loginFormData')
  const registerFormData = storeBinding(store, 'registerFormData')

  const isOffline = computed((): boolean => coreStore.isOfflineProject)

  const passwordsMatch = computed((): boolean =>
    isPasswordConfirmed(store.registerFormData.password, store.registerFormData.confirmPassword)
  )

  const isLoginValid = computed((): boolean => {
    if (!coreStore.currentProject) return false
    if (isOffline.value) return store.loginFormData.username.trim().length >= MIN_LOGIN_LENGTH
    if (store.loginFormData.username.trim().length < MIN_LOGIN_LENGTH) return false
    return store.loginFormData.password.length >= MIN_PASSWORD_LENGTH
  })

  const isRegisterValid = computed((): boolean => {
    if (!coreStore.currentProject) return false
    return (
      store.registerFormData.login.trim().length >= MIN_LOGIN_LENGTH &&
      store.registerFormData.password.length >= MIN_PASSWORD_LENGTH &&
      store.registerFormData.confirmPassword.length > 0 &&
      passwordsMatch.value
    )
  })

  const loginUsernameHint = computed((): string => {
    const username = store.loginFormData.username.trim()
    if (username === '' || username.length >= MIN_LOGIN_LENGTH) return ''
    return minLengthHint('Логин', MIN_LOGIN_LENGTH)
  })

  const loginPasswordHint = computed((): string => {
    const { password } = store.loginFormData
    if (password === '' || password.length >= MIN_PASSWORD_LENGTH) return ''
    return minLengthHint('Пароль', MIN_PASSWORD_LENGTH)
  })

  const registerLoginHint = computed((): string => {
    const { login } = store.registerFormData
    if (!login || login.trim().length >= MIN_LOGIN_LENGTH) return ''
    return minLengthHint('Логин', MIN_LOGIN_LENGTH)
  })

  const registerPasswordHint = computed((): string => {
    const { password } = store.registerFormData
    if (!password || password.length >= MIN_PASSWORD_LENGTH) return ''
    return minLengthHint('Пароль', MIN_PASSWORD_LENGTH)
  })

  const loadSavedCredentials = (): void => {
    if (store.isLoggedIn) return

    const [firstLogin] = store.logins
    if (firstLogin !== undefined && !store.loginFormData.username) {
      store.loginFormData.username = firstLogin
    }
  }

  const clearError = (): void => {
    errorMessage.value = ''
  }

  const reportAuthError = (e: unknown): void => {
    reportError('Ошибка авторизации', e)
    errorMessage.value = getErrorMessage(e)
  }

  const submitLogin = async (): Promise<void> => {
    if (isLoading.value) return

    isLoading.value = true
    errorMessage.value = ''
    const scope = captureProjectScope((): string => coreStore.currentProject)
    const username = store.loginFormData.username.trim()
    store.loginFormData.username = username

    try {
      await authLogin(
        scope.project,
        username,
        store.loginFormData.password,
        store.loginFormData.rememberMe
      )
      if (!scope.isCurrent()) return
      store.errorMessage = ''

      await refreshSession(scope, store.applySession, 'Не удалось обновить сессию после входа')

      await loadAccounts()
      if (!scope.isCurrent()) return
      store.closeAuthForm()
      notification.show('Авторизация прошла успешно')
    } catch (e: unknown) {
      if (!scope.isCurrent()) return
      reportAuthError(e)
    } finally {
      if (scope.isCurrent()) isLoading.value = false
    }
  }

  const handleLogin = async (): Promise<void> => {
    if (!isLoginValid.value) return
    await submitLogin()
  }

  const handleRegister = async (): Promise<void> => {
    if (!isRegisterValid.value || isLoading.value) return

    isLoading.value = true
    errorMessage.value = ''
    const scope = captureProjectScope((): string => coreStore.currentProject)

    const { login: rawLogin, password } = store.registerFormData
    const login = rawLogin.trim()
    store.registerFormData.login = login

    try {
      await authRegister(
        scope.project,
        login,
        password
      )
      if (!scope.isCurrent()) return

      notification.show('Аккаунт успешно создан. Ожидайте одобрения администратора.')
      await loadAccounts()
      if (!scope.isCurrent()) return

      store.registerFormData = { login: '', password: '', confirmPassword: '' }
      store.closeAuthForm()
      store.activeSubTab = AUTH_LOGIN_TAB
    } catch (e: unknown) {
      if (!scope.isCurrent()) return
      reportAuthError(e)
    } finally {
      if (scope.isCurrent()) isLoading.value = false
    }
  }

  onMounted(loadSavedCredentials)

  return {
    isLoading,
    errorMessage,
    clearError,
    logins,
    loginFormData,
    registerFormData,
    isOffline,
    passwordsMatch,
    isLoginValid,
    isRegisterValid,
    loginUsernameHint,
    loginPasswordHint,
    registerLoginHint,
    registerPasswordHint,
    handleLogin,
    handleRegister,
  }
}
