import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { authLogin, authLogins, authRegister, getSessionInfo } from '@/06-shared/api'
import { useAuth } from '../useAuth'
import { useAccounts } from '../useAccounts'
import { withSetup } from '@/test-support/withSetup'
import {
  useAccountsStore,
  useCoreStore,
  useNotificationStore,
  MIN_LOGIN_LENGTH,
  MIN_PASSWORD_LENGTH,
} from '@/05-entities'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig, setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogin: vi.fn(),
  authRegister: vi.fn(),
  authLogins: vi.fn(),
  getSessionInfo: vi.fn(),
}))

const setupAuth = () => {
  const { result, unmount } = withSetup(() => useAuth())
  return { auth: result, unmount }
}

const fillLoginForm = (): void => {
  setProjectScope(useCoreStore(), 'proj')
  useAccountsStore().loginFormData = {
    username: 'user',
    password: 'password',
    rememberMe: true,
  }
}

describe('useAuth', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('requires a project, a login and a password for an online project', () => {
    const { auth, unmount } = setupAuth()
    expect(auth.isLoginValid.value).toBe(false)

    setProjectScope(useCoreStore(), 'proj')
    expect(auth.isLoginValid.value).toBe(false)

    useAccountsStore().loginFormData.username = 'user'
    expect(auth.isLoginValid.value).toBe(false)

    useAccountsStore().loginFormData.password = 'password'
    expect(auth.isLoginValid.value).toBe(true)
    unmount()
  })

  it('validates the login by its trimmed length', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    store.loginFormData.username = '  abc  '
    store.loginFormData.password = 'password'
    expect(auth.isLoginValid.value).toBe(false)

    store.loginFormData.username = '  user  '
    expect(auth.isLoginValid.value).toBe(true)
    unmount()
  })

  it('requires matching filled passwords for registration', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    store.registerFormData = { login: 'user', password: 'password', confirmPassword: '' }
    expect(auth.isRegisterValid.value).toBe(false)

    store.registerFormData.confirmPassword = 'mismatch'
    expect(auth.isRegisterValid.value).toBe(false)
    expect(auth.passwordsMatch.value).toBe(false)

    store.registerFormData.confirmPassword = 'password'
    expect(auth.isRegisterValid.value).toBe(true)
    expect(auth.passwordsMatch.value).toBe(true)
    unmount()
  })

  it('explains the login requirement while the registration login is too short', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    expect(auth.registerLoginHint.value).toBe('')

    store.registerFormData.login = 'abc'
    expect(auth.registerLoginHint.value).toBe(`Логин: минимум ${MIN_LOGIN_LENGTH} символа`)
    expect(auth.registerLoginHint.value).toContain(String(MIN_LOGIN_LENGTH))

    store.registerFormData.login = 'user'
    expect(auth.registerLoginHint.value).toBe('')
    unmount()
  })

  it('explains the login requirement for a space-padded registration login', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    store.registerFormData.login = '  abc  '
    expect(auth.registerLoginHint.value).toBe(`Логин: минимум ${MIN_LOGIN_LENGTH} символа`)

    store.registerFormData.login = '  user  '
    expect(auth.registerLoginHint.value).toBe('')
    unmount()
  })

  it('explains the password requirement while the registration password is too short', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    expect(auth.registerPasswordHint.value).toBe('')

    store.registerFormData.password = 'pas'
    expect(auth.registerPasswordHint.value).toBe(`Пароль: минимум ${MIN_PASSWORD_LENGTH} символов`)
    expect(auth.registerPasswordHint.value).toContain(String(MIN_PASSWORD_LENGTH))

    store.registerFormData.password = 'password'
    expect(auth.registerPasswordHint.value).toBe('')
    unmount()
  })

  it('prefills the login from saved accounts on mount', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    store.setLogins('proj', ['alice', 'bob'])
    const { unmount } = setupAuth()
    expect(store.loginFormData.username).toBe('alice')
    unmount()
  })

  it('does not overwrite a typed username on mount', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    store.setLogins('proj', ['alice'])
    store.loginFormData.username = 'carol'
    const { unmount } = setupAuth()
    expect(store.loginFormData.username).toBe('carol')
    unmount()
  })

  it('skips the prefill for an already logged in user', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    store.session = { uuid: 'u-1', username: 'alice' }
    store.setLogins('proj', ['alice'])
    const { unmount } = setupAuth()
    expect(store.loginFormData.username).toBe('')
    unmount()
  })

  it('logs in, hydrates the session and closes the form', async () => {
    fillLoginForm()
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'user' })
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(authLogin).toHaveBeenCalledWith('proj', 'user', 'password', true)
    const accountsStore = useAccountsStore()
    expect(accountsStore.session).toEqual({ uuid: 'u-1', username: 'user' })
    expect(accountsStore.isLoggedIn).toBe(true)
    expect(accountsStore.showAuthForm).toBe(false)
    expect(useNotificationStore().message).toBe('Авторизация прошла успешно')
    expect(auth.isLoading.value).toBe(false)
    expect(auth.errorMessage.value).toBe('')
    unmount()
  })

  it('clears the stale select error after a successful login', async () => {
    fillLoginForm()
    const store = useAccountsStore()
    store.errorMessage = 'Нет сохранённых учётных данных для "user", войдите с паролем'
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'user' })
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(store.errorMessage).toBe('')
    unmount()
  })

  it('clears the stale select error even when the session command returns null', async () => {
    fillLoginForm()
    const store = useAccountsStore()
    store.errorMessage = 'Нет сохранённых учётных данных для "user", войдите с паролем'
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    vi.mocked(authLogins).mockResolvedValue([])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(store.errorMessage).toBe('')
    unmount()
  })

  it('completes the flow when the session command returns null', async () => {
    fillLoginForm()
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    vi.mocked(authLogins).mockResolvedValue([])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(useAccountsStore().isLoggedIn).toBe(false)
    expect(useAccountsStore().showAuthForm).toBe(false)
    unmount()
  })

  it('does not keep the password in the store after a successful login', async () => {
    fillLoginForm()
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'user' })
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    const store = useAccountsStore()
    expect(store.showAuthForm).toBe(false)
    expect(store.loginFormData.password).toBe('')
    expect(store.loginFormData.username).toBe('user')
    unmount()
  })

  it('trims the username before sending it to the backend', async () => {
    setProjectScope(useCoreStore(), 'proj')
    useAccountsStore().loginFormData = {
      username: '  user  ',
      password: 'password',
      rememberMe: true,
    }
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    vi.mocked(authLogins).mockResolvedValue([])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(authLogin).toHaveBeenCalledWith('proj', 'user', 'password', true)
    expect(useAccountsStore().loginFormData.username).toBe('user')
    unmount()
  })

  it('keeps the password for a retry when the login fails', async () => {
    fillLoginForm()
    useAccountsStore().showAuthForm = true
    vi.mocked(authLogin).mockRejectedValue({ code: 'bad_credentials', message: 'Неверный пароль' })
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(useAccountsStore().loginFormData.password).toBe('password')
    unmount()
  })

  it('surfaces the command error and keeps the form open on login failure', async () => {
    fillLoginForm()
    useAccountsStore().showAuthForm = true
    vi.mocked(authLogin).mockRejectedValue({ code: 'bad_credentials', message: 'Неверный пароль' })
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(auth.errorMessage.value).toBe('Неверный пароль')
    expect(auth.isLoading.value).toBe(false)
    expect(useAccountsStore().isLoggedIn).toBe(false)
    expect(useAccountsStore().showAuthForm).toBe(true)
    expect(console.error).toHaveBeenCalledWith('Ошибка авторизации', expect.anything())
    unmount()
  })

  it('clears the auth error through clearError', async () => {
    fillLoginForm()
    useAccountsStore().showAuthForm = true
    vi.mocked(authLogin).mockRejectedValue({ code: 'bad_credentials', message: 'Неверный пароль' })
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()
    expect(auth.errorMessage.value).toBe('Неверный пароль')

    auth.clearError()

    expect(auth.errorMessage.value).toBe('')
    unmount()
  })

  it('does not submit an invalid or already running login', async () => {
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()
    expect(authLogin).not.toHaveBeenCalled()

    fillLoginForm()
    let releaseLogin: () => void = () => {}
    vi.mocked(authLogin).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseLogin = resolve
        }),
    )
    const first = auth.handleLogin()
    await auth.handleLogin()
    expect(authLogin).toHaveBeenCalledTimes(1)

    releaseLogin()
    await first
    unmount()
  })

  it('does not apply the login result when the project changed during the login', async () => {
    fillLoginForm()
    useAccountsStore().showAuthForm = true
    vi.mocked(authLogin).mockImplementationOnce(async () => {
      setProjectScope(useCoreStore(), 'other')
      useAccountsStore().reset()
    })
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'user' })
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    const accountsStore = useAccountsStore()
    expect(accountsStore.session).toBeNull()
    expect(accountsStore.isLoggedIn).toBe(false)
    expect(useNotificationStore().message).toBe('')
    expect(auth.isLoading.value).toBe(false)
    unmount()
  })

  it('does not resurrect the session or drop the shared loading flag when the project switches during the session read', async () => {
    fillLoginForm()
    const accounts = useAccountsStore()
    accounts.showAuthForm = true
    vi.mocked(authLogin).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockImplementationOnce(async () => {
      setProjectScope(useCoreStore(), 'other')
      accounts.authLoading = true
      return { uuid: 'u-1', username: 'user' }
    })
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(accounts.session).toBeNull()
    expect(accounts.isLoggedIn).toBe(false)
    expect(accounts.showAuthForm).toBe(true)
    expect(useNotificationStore().message).toBe('')
    expect(accounts.authLoading).toBe(true)
    unmount()
  })

  it('keeps the shared loading flag when the registration completes after a project switch', async () => {
    setProjectScope(useCoreStore(), 'proj')
    const accounts = useAccountsStore()
    accounts.showAuthForm = true
    accounts.registerFormData = {
      login: 'user',
      password: 'password',
      confirmPassword: 'password',
    }
    vi.mocked(authRegister).mockImplementationOnce(async () => {
      setProjectScope(useCoreStore(), 'other')
      accounts.authLoading = true
    })
    const { auth, unmount } = setupAuth()

    await auth.handleRegister()

    expect(accounts.registerFormData.login).toBe('user')
    expect(accounts.showAuthForm).toBe(true)
    expect(accounts.authLoading).toBe(true)
    unmount()
  })

  it('does not surface a login error for a project that changed during the login', async () => {
    fillLoginForm()
    useAccountsStore().showAuthForm = true
    vi.mocked(authLogin).mockImplementation(async () => {
      setProjectScope(useCoreStore(), 'other')
      throw new Error('Неверный пароль')
    })
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(auth.errorMessage.value).toBe('')
    expect(useAccountsStore().isLoggedIn).toBe(false)
    unmount()
  })

  it('registers, resets the form and switches to the login tab', async () => {
    setProjectScope(useCoreStore(), 'proj')
    useAccountsStore().registerFormData = {
      login: 'user',
      password: 'password',
      confirmPassword: 'password',
    }
    vi.mocked(authLogins).mockResolvedValue([])
    const { auth, unmount } = setupAuth()

    await auth.handleRegister()

    expect(authRegister).toHaveBeenCalledWith('proj', 'user', 'password')
    const store = useAccountsStore()
    expect(store.registerFormData).toEqual({ login: '', password: '', confirmPassword: '' })
    expect(store.showAuthForm).toBe(false)
    expect(store.activeSubTab).toBe('login')
    expect(useNotificationStore().message).toContain('Аккаунт успешно создан')
    expect(auth.isLoading.value).toBe(false)
    unmount()
  })

  it('trims the registration login before sending it to the backend', async () => {
    setProjectScope(useCoreStore(), 'proj')
    useAccountsStore().registerFormData = {
      login: '  user  ',
      password: 'password',
      confirmPassword: 'password',
    }
    vi.mocked(authLogins).mockResolvedValue([])
    const { auth, unmount } = setupAuth()

    await auth.handleRegister()

    expect(authRegister).toHaveBeenCalledWith('proj', 'user', 'password')
    unmount()
  })

  it('surfaces the registration error and keeps the form', async () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    store.showAuthForm = true
    store.registerFormData = {
      login: 'user',
      password: 'password',
      confirmPassword: 'password',
    }
    vi.mocked(authRegister).mockRejectedValue(new Error('login taken'))
    const { auth, unmount } = setupAuth()

    await auth.handleRegister()

    expect(auth.errorMessage.value).toBe('login taken')
    expect(store.registerFormData.login).toBe('user')
    expect(store.showAuthForm).toBe(true)
    expect(console.error).toHaveBeenCalledWith('Ошибка авторизации', expect.anything())
    unmount()
  })

  it('completes the login when the session read fails after the auth command', async () => {
    fillLoginForm()
    useAccountsStore().showAuthForm = true
    vi.mocked(authLogin).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockRejectedValue(new Error('session read down'))
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(auth.errorMessage.value).toBe('')
    expect(useAccountsStore().showAuthForm).toBe(false)
    expect(useNotificationStore().message).toBe('Авторизация прошла успешно')
    expect(console.error).toHaveBeenCalledWith('Не удалось обновить сессию после входа', expect.anything())
    unmount()
  })

  it('rehydrates the backend session on the accounts page after a failed session read', async () => {
    fillLoginForm()
    vi.mocked(authLogin).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockRejectedValueOnce(new Error('session read down'))
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'user' })
    vi.mocked(authLogins).mockResolvedValue(['user'])
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(auth.errorMessage.value).toBe('')
    expect(useAccountsStore().session).toBeNull()
    unmount()

    const accounts = withSetup(() => useAccounts())
    await vi.waitFor(() => expect(useAccountsStore().session).toEqual({ uuid: 'u-1', username: 'user' }))
    accounts.unmount()
  })

  it('wipes the registration passwords when the form is closed after a failed registration', async () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    store.showAuthForm = true
    store.registerFormData = {
      login: 'user',
      password: 'password',
      confirmPassword: 'password',
    }
    vi.mocked(authRegister).mockRejectedValue(new Error('login taken'))
    const { auth, unmount } = setupAuth()

    await auth.handleRegister()
    store.closeAuthForm()

    expect(store.showAuthForm).toBe(false)
    expect(store.registerFormData.login).toBe('user')
    expect(store.registerFormData.password).toBe('')
    expect(store.registerFormData.confirmPassword).toBe('')
    unmount()
  })

  it('does not submit an invalid registration', async () => {
    const { auth, unmount } = setupAuth()
    await auth.handleRegister()
    expect(authRegister).not.toHaveBeenCalled()
    unmount()
  })

  it('explains the login requirement while the login form is too short', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    expect(auth.loginUsernameHint.value).toBe('')

    store.loginFormData.username = 'abc'
    expect(auth.loginUsernameHint.value).toBe(`Логин: минимум ${MIN_LOGIN_LENGTH} символа`)

    store.loginFormData.username = '   '
    expect(auth.loginUsernameHint.value).toBe('')

    store.loginFormData.username = 'user'
    expect(auth.loginUsernameHint.value).toBe('')
    unmount()
  })

  it('explains the password requirement while the login password is too short', () => {
    setProjectScope(useCoreStore(), 'proj')
    const store = useAccountsStore()
    const { auth, unmount } = setupAuth()

    expect(auth.loginPasswordHint.value).toBe('')

    store.loginFormData.password = 'pas'
    expect(auth.loginPasswordHint.value).toBe(`Пароль: минимум ${MIN_PASSWORD_LENGTH} символов`)

    store.loginFormData.password = 'password'
    expect(auth.loginPasswordHint.value).toBe('')
    unmount()
  })

  it('does not require a password for an offline project', () => {
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: false }))
    useAccountsStore().loginFormData.username = 'user'
    const { auth, unmount } = setupAuth()

    expect(auth.isOffline.value).toBe(true)
    expect(auth.isLoginValid.value).toBe(true)
    unmount()
  })

  it('validates the offline login by its trimmed length', () => {
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: false }))
    useAccountsStore().loginFormData.username = '  ab  '
    const { auth, unmount } = setupAuth()

    expect(auth.isLoginValid.value).toBe(false)

    useAccountsStore().loginFormData.username = '  user  '
    expect(auth.isLoginValid.value).toBe(true)
    unmount()
  })

  it('requires a project for the offline login', () => {
    useAccountsStore().loginFormData.username = 'user'
    const { auth, unmount } = setupAuth()

    expect(auth.isLoginValid.value).toBe(false)
    unmount()
  })

  it('falls back to the server validation for an online project', () => {
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: true }))
    useAccountsStore().loginFormData.username = 'user'
    const { auth, unmount } = setupAuth()

    expect(auth.isOffline.value).toBe(false)
    expect(auth.isLoginValid.value).toBe(false)

    useAccountsStore().loginFormData.password = 'password'
    expect(auth.isLoginValid.value).toBe(true)
    unmount()
  })

  it('does not submit an invalid offline login', async () => {
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: false }))
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(authLogin).not.toHaveBeenCalled()
    unmount()
  })

  it('logs in without a password for an offline project', async () => {
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'user' })
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: false }))
    useAccountsStore().loginFormData.username = 'user'
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(authLogin).toHaveBeenCalledWith('proj', 'user', '', false)
    expect(useAccountsStore().showAuthForm).toBe(false)
    expect(useNotificationStore().message).toBe('Авторизация прошла успешно')
    unmount()
  })

  it('trims the nickname before an offline login', async () => {
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: false }))
    useAccountsStore().loginFormData.username = '  user  '
    const { auth, unmount } = setupAuth()

    await auth.handleLogin()

    expect(authLogin).toHaveBeenCalledWith('proj', 'user', '', false)
    unmount()
  })
})
