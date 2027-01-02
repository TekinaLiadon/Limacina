import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { authLogins, authRefresh, clearSession, deleteAccount, getSessionInfo } from '@/06-shared/api'
import { AUTH_LOGIN_TAB, useAccountsStore, useCoreStore, useLaunchStore, useNotificationStore } from '@/05-entities'
import type { SessionInfo } from '@/06-shared'
import { useAccounts } from '../useAccounts'
import { withSetup } from '@/test-support/withSetup'
import { setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  clearSession: vi.fn(),
  deleteAccount: vi.fn(),
  getSessionInfo: vi.fn(),
}))

const makeSession = (username: string): SessionInfo => ({ uuid: 'u-1', username })

describe('useAccounts', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(authLogins).mockReset()
    vi.mocked(authRefresh).mockReset()
    vi.mocked(clearSession).mockReset()
    vi.mocked(deleteAccount).mockReset()
    vi.mocked(getSessionInfo).mockReset()
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(clearSession).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    setProjectScope(useCoreStore(), 'proj')
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  const setupAccounts = (): ReturnType<typeof useAccounts> => {
    const { result } = withSetup(() => useAccounts())
    return result
  }

  it('skips the mount load when autoInit is false', async () => {
    vi.mocked(authLogins).mockResolvedValue(['alice'])
    vi.mocked(getSessionInfo).mockResolvedValue(makeSession('alice'))
    const { result: accounts } = withSetup(() => useAccounts({ autoInit: false }))
    await Promise.resolve()

    expect(authLogins).not.toHaveBeenCalled()
    expect(getSessionInfo).not.toHaveBeenCalled()
    expect(accounts.logins.value).toEqual([])
  })

  it('loads the logins and the saved session on mount', async () => {
    vi.mocked(authLogins).mockResolvedValue(['alice', 'bob'])
    vi.mocked(getSessionInfo).mockResolvedValue(makeSession('alice'))

    const accounts = setupAccounts()
    await vi.waitFor(() => expect(accounts.isLoading.value).toBe(false))

    expect(accounts.logins.value).toEqual(['alice', 'bob'])
    const accountsStore = useAccountsStore()
    expect(accountsStore.isLoggedIn).toBe(true)
    expect(accountsStore.session).toEqual(makeSession('alice'))
    expect(accountsStore.selectedUsername).toBe('alice')
  })

  it('restores the backend session for the default saved login on mount', async () => {
    vi.mocked(authLogins).mockResolvedValue(['alice', 'bob'])
    vi.mocked(getSessionInfo)
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce(makeSession('alice'))
    vi.mocked(authRefresh).mockResolvedValue(undefined)

    const accounts = setupAccounts()
    await vi.waitFor(() => expect(useAccountsStore().session).toEqual(makeSession('alice')))

    expect(authRefresh).toHaveBeenCalledWith('proj', 'alice')
    expect(accounts.selectedUsername.value).toBe('alice')
    expect(useAccountsStore().currentUsername).toBe('alice')
  })

  it('restores the backend session for the default login after a project switch', async () => {
    vi.mocked(authLogins).mockResolvedValue([])
    const accounts = setupAccounts()
    await vi.waitFor(() => expect(getSessionInfo).toHaveBeenCalledTimes(1))
    const store = useAccountsStore()
    store.setLogins('beta', ['diana'])
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockResolvedValueOnce(makeSession('diana'))

    setProjectScope(useCoreStore(), 'beta')
    await vi.waitFor(() => expect(store.session).toEqual(makeSession('diana')))

    expect(authRefresh).toHaveBeenCalledWith('beta', 'diana')
    expect(accounts.selectedUsername.value).toBe('diana')
  })

  it('keeps the default login selected when the silent session restore fails', async () => {
    vi.mocked(authLogins).mockResolvedValue(['alice'])
    vi.mocked(authRefresh).mockRejectedValue(new Error('no credentials'))

    setupAccounts()
    await vi.waitFor(() => expect(console.error).toHaveBeenCalled())

    expect(useAccountsStore().session).toBeNull()
    expect(useAccountsStore().currentUsername).toBe('alice')
  })

  it('stays logged out when there is no saved session', async () => {
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(clearSession).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockResolvedValue(null)

    const accounts = setupAccounts()
    await vi.waitFor(() => expect(accounts.isLoading.value).toBe(false))

    expect(useAccountsStore().isLoggedIn).toBe(false)
    expect(accounts.selectedUsername.value).toBe('')
  })

  it('reports the logins load failure', async () => {
    vi.mocked(authLogins).mockRejectedValue(new Error('ipc down'))
    vi.mocked(getSessionInfo).mockResolvedValue(null)

    const accounts = setupAccounts()
    await vi.waitFor(() => expect(useAccountsStore().loginsError).toBe('ipc down'))

    expect(accounts.logins.value).toEqual([])
  })

  it('keeps the silent failure for the session check', async () => {
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(getSessionInfo).mockRejectedValue(new Error('ipc down'))

    const accounts = setupAccounts()
    await vi.waitFor(() => expect(console.error).toHaveBeenCalled())

    expect(useAccountsStore().isLoggedIn).toBe(false)
    void accounts
  })

  it('switches the account and hydrates the session', async () => {
    const accounts = setupAccounts()
    accounts.selectedUsername.value = 'alice'
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockResolvedValue(makeSession('bob'))

    await accounts.handleSelect('bob')

    expect(authRefresh).toHaveBeenCalledWith('proj', 'bob')
    const accountsStore = useAccountsStore()
    expect(accountsStore.session).toEqual(makeSession('bob'))
    expect(accountsStore.isLoggedIn).toBe(true)
    expect(accounts.selectedUsername.value).toBe('bob')
    expect(accounts.isLoading.value).toBe(false)
  })

  it('clears the previous launch error when the account changes', async () => {
    const launch = useLaunchStore()
    launch.loginError = 'Не удалось запустить игру'
    const accounts = setupAccounts()
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockResolvedValue(makeSession('bob'))

    await accounts.handleSelect('bob')

    expect(launch.loginError).toBe('')
  })

  it('keeps the new selection when the session read fails after a successful refresh', async () => {
    const accountsStore = useAccountsStore()
    accountsStore.session = makeSession('alice')
    const accounts = setupAccounts()
    accounts.selectedUsername.value = 'alice'
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockRejectedValue(new Error('ipc down'))

    await accounts.handleSelect('bob')

    expect(authRefresh).toHaveBeenCalledTimes(1)
    expect(authRefresh).toHaveBeenCalledWith('proj', 'bob')
    expect(accounts.selectedUsername.value).toBe('bob')
    expect(accounts.errorMessage.value).toBe('ipc down')
    expect(console.error).toHaveBeenCalledWith('Не удалось загрузить сессию аккаунта', expect.anything())
    expect(accountsStore.session).toBeNull()
    expect(accountsStore.isLoggedIn).toBe(false)
  })

  it('reverts the selection and keeps the previous session on failure', async () => {
    const accountsStore = useAccountsStore()
    accountsStore.session = makeSession('alice')
    const accounts = setupAccounts()
    accounts.selectedUsername.value = 'alice'
    vi.mocked(authRefresh).mockRejectedValue(new Error('bad token'))

    await accounts.handleSelect('bob')

    expect(accounts.selectedUsername.value).toBe('alice')
    expect(accounts.errorMessage.value).toBe('bad token')
    expect(accountsStore.isLoggedIn).toBe(true)
    expect(accountsStore.session).toEqual(makeSession('alice'))
  })

  it('stays logged out when a select fails without a previous session', async () => {
    const accounts = setupAccounts()
    vi.mocked(authRefresh).mockRejectedValue(new Error('no credentials'))

    await accounts.handleSelect('bob')

    expect(accounts.selectedUsername.value).toBe('')
    expect(accounts.errorMessage.value).toBe('no credentials')
    expect(useAccountsStore().isLoggedIn).toBe(false)
  })

  it('opens the password form when the account has no saved credentials', async () => {
    const accountsStore = useAccountsStore()
    const accounts = setupAccounts()
    vi.mocked(authRefresh).mockRejectedValue({
      code: 'auth_no_saved_credentials',
      message: 'Нет сохранённых учётных данных для "bob", войдите с паролем',
    })

    await accounts.handleSelect('bob')

    expect(accountsStore.showAuthForm).toBe(true)
    expect(accountsStore.activeSubTab).toBe(AUTH_LOGIN_TAB)
    expect(accountsStore.loginFormData.username).toBe('bob')
    expect(accountsStore.authError).toBe('Нет сохранённых учётных данных для "bob", войдите с паролем')
    expect(accounts.selectedUsername.value).toBe('')
  })

  it('keeps the account list error for other select failures', async () => {
    const accountsStore = useAccountsStore()
    const accounts = setupAccounts()
    vi.mocked(authRefresh).mockRejectedValue({ code: 'auth_server', message: 'Сервер недоступен' })

    await accounts.handleSelect('bob')

    expect(accountsStore.showAuthForm).toBe(false)
    expect(accountsStore.authError).toBe('')
    expect(accounts.errorMessage.value).toBe('Сервер недоступен')
  })

  it('ignores a select while another select is running', async () => {
    let releaseRefresh: () => void = () => {}
    vi.mocked(authRefresh).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseRefresh = resolve
        }),
    )
    const accounts = setupAccounts()
    accounts.selectedUsername.value = 'alice'

    const first = accounts.handleSelect('bob')
    const second = await accounts.handleSelect('carol')

    expect(second).toBeUndefined()
    expect(authRefresh).toHaveBeenCalledTimes(1)
    expect(authRefresh).toHaveBeenCalledWith('proj', 'bob')
    expect(accounts.isLoading.value).toBe(true)

    releaseRefresh()
    await first

    expect(accounts.selectedUsername.value).toBe('bob')
    expect(accounts.isLoading.value).toBe(false)
    expect(accounts.errorMessage.value).toBe('')
  })

  it('does not apply a session checked for a project that changed during the check', async () => {
    vi.mocked(authLogins).mockResolvedValue([])
    vi.mocked(getSessionInfo).mockImplementation(async () => {
      setProjectScope(useCoreStore(), 'other')
      return makeSession('alice')
    })

    setupAccounts()
    await vi.waitFor(() => expect(getSessionInfo).toHaveBeenCalledTimes(1))
    await new Promise((resolve) => { setTimeout(resolve, 0) })

    const accountsStore = useAccountsStore()
    expect(accountsStore.isLoggedIn).toBe(false)
    expect(accountsStore.session).toBeNull()
    expect(accountsStore.selectedUsername).toBe('')
  })

  it('leaves no stale selection or session when the project changed during a select', async () => {
    const accountsStore = useAccountsStore()
    accountsStore.session = makeSession('alice')
    const accounts = setupAccounts()
    accounts.selectedUsername.value = 'alice'
    vi.mocked(authRefresh).mockImplementation(async () => {
      setProjectScope(useCoreStore(), 'other')
      accountsStore.clearSessionState()
      accountsStore.reset()
    })

    await accounts.handleSelect('bob')

    expect(accountsStore.isLoggedIn).toBe(false)
    expect(accountsStore.session).toBeNull()
    expect(accountsStore.selectedUsername).toBe('')
    expect(accounts.isLoading.value).toBe(false)
    expect(accounts.errorMessage.value).toBe('')
  })

  it('does not surface a select error for a project that changed during the select', async () => {
    const accounts = setupAccounts()
    vi.mocked(authRefresh).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockImplementation(async () => {
      setProjectScope(useCoreStore(), 'other')
      throw new Error('ipc down')
    })

    await accounts.handleSelect('bob')

    expect(accounts.errorMessage.value).toBe('')
    expect(accounts.selectedUsername.value).toBe('bob')
  })

  it('shows the login form on the login tab', () => {
    const accountsStore = useAccountsStore()
    accountsStore.activeSubTab = 'register'
    const accounts = setupAccounts()

    accounts.showLoginForm()

    expect(accountsStore.showAuthForm).toBe(true)
    expect(accountsStore.activeSubTab).toBe(AUTH_LOGIN_TAB)
  })

  it('TC-52: deletes the account after confirmation and clears the active session', async () => {
    const accountsStore = useAccountsStore()
    accountsStore.setLogins('proj', ['alice', 'bob'])
    accountsStore.session = { uuid: 'u-1', username: 'alice' }
    vi.mocked(deleteAccount).mockResolvedValue(undefined)
    vi.mocked(authLogins).mockResolvedValue(['bob'])
    const accounts = setupAccounts()

    const pending = accounts.handleDeleteAccount('alice')
    expect(useNotificationStore().popupTone).toBe('danger')
    useNotificationStore().resolvePopup(true)
    await pending

    expect(deleteAccount).toHaveBeenCalledWith('proj', 'alice')
    expect(clearSession).toHaveBeenCalledTimes(1)
    expect(accountsStore.session).toBeNull()
    expect(accountsStore.isLoggedIn).toBe(false)
    expect(accountsStore.selectedUsername).toBe('')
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
    const accounts = setupAccounts()

    const pending = accounts.handleDeleteAccount('alice')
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
    const accounts = setupAccounts()

    const pending = accounts.handleDeleteAccount('alice')
    useNotificationStore().resolvePopup(false)
    await pending

    expect(deleteAccount).not.toHaveBeenCalled()
  })

  it('shows the deletion error', async () => {
    vi.mocked(deleteAccount).mockRejectedValue(new Error('account busy'))
    const accounts = setupAccounts()

    const pending = accounts.handleDeleteAccount('alice')
    useNotificationStore().resolvePopup(true)
    await pending

    expect(useNotificationStore().message).toBe('account busy')
  })
})
