import { describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore } from '@/05-entities'
import { setProjectScope } from '@/test-support/projectScope'
import { useAccountsStore } from '../accountsStore'

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  generateIdenticon: vi.fn((username: string): string => `data:image/png;base64,${username}`),
}))

describe('useAccountsStore', () => {
  it('starts with an empty login form and no saved logins', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    expect(store.logins).toEqual([])
    expect(store.loginFormData).toEqual({ username: '', password: '', rememberMe: false })
    expect(store.registerFormData).toEqual({
      login: '',
      password: '',
      confirmPassword: '',
    })
    expect(store.isLoginsLoading).toBe(false)
    expect(store.loginsError).toBe('')
    expect(store.authLoading).toBe(false)
    expect(store.authError).toBe('')
  })

  it('starts without an active auth form and logged out', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    expect(store.showAuthForm).toBe(false)
    expect(store.activeSubTab).toBe('login')
    expect(store.selectedUsername).toBe('')
    expect(store.isLoading).toBe(false)
    expect(store.isLoggedIn).toBe(false)
    expect(store.session).toBeNull()
  })

  it('applySession stores the session and marks the user logged in', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.applySession({ uuid: 'u1', username: 'Steve' })
    expect(store.session).toEqual({ uuid: 'u1', username: 'Steve' })
    expect(store.isLoggedIn).toBe(true)
    expect(store.selectedUsername).toBe('Steve')
    expect(store.currentUsername).toBe('Steve')
  })

  it('derives the current username with the session, selection and login list priority', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha')
    const store = useAccountsStore()
    expect(store.currentUsername).toBe('')

    store.setLogins('Alpha', ['alice', 'bob'])
    expect(store.currentUsername).toBe('alice')

    store.selectedUsername = 'bob'
    expect(store.currentUsername).toBe('bob')

    store.session = { uuid: 'u1', username: 'carol' }
    expect(store.currentUsername).toBe('carol')

    store.session = null
    store.selectedUsername = ''
    store.setLogins('Alpha', [])
    expect(store.currentUsername).toBe('')
  })

  it('derives the current identicon from the same username priority', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
    const store = useAccountsStore()
    expect(store.currentIdenticon).toBe('')

    store.setLogins('Alpha', ['alice'])
    expect(store.currentIdenticon).toBe('data:image/png;base64,alice')

    store.selectedUsername = 'bob'
    expect(store.currentIdenticon).toBe('data:image/png;base64,bob')

    store.session = { uuid: 'u1', username: 'carol' }
    expect(store.currentIdenticon).toBe('data:image/png;base64,carol')

    store.session = null
    store.selectedUsername = ''
    store.setLogins('Alpha', [])
    expect(store.currentIdenticon).toBe('')
  })

  it('switches the identicon with the project logins', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
    const store = useAccountsStore()
    store.setLogins('Alpha', ['alice'])
    store.setLogins('Beta', ['bob'])

    expect(store.currentIdenticon).toBe('data:image/png;base64,alice')

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.currentIdenticon).toBe('data:image/png;base64,bob')
  })

  it('keeps the saved logins per project and shows only the current project list', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
    const store = useAccountsStore()
    store.setLogins('Alpha', ['alice'])
    store.setLogins('Beta', ['bob'])

    expect(store.logins).toEqual(['alice'])
    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.logins).toEqual(['bob'])
  })

  it('does not show the logins of another project when the current one has none', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
    const store = useAccountsStore()
    store.setLogins('Alpha', ['alice'])

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])

    expect(store.logins).toEqual([])
  })

  it('derives isLoggedIn from the stored session', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.session = { uuid: 'u1', username: 'Steve' }
    expect(store.isLoggedIn).toBe(true)

    store.session = null

    expect(store.isLoggedIn).toBe(false)
  })

  it('clearSessionState resets the session fields together', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.applySession({ uuid: 'u1', username: 'Steve' })

    store.clearSessionState()

    expect(store.isLoggedIn).toBe(false)
    expect(store.session).toBeNull()
  })

  it('applySession clears the stale select error', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.errorMessage = 'Нет сохранённых учётных данных'

    store.applySession({ uuid: 'u1', username: 'Steve' })

    expect(store.errorMessage).toBe('')
  })

  it('clearSessionState clears the stale select error', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.errorMessage = 'Нет сохранённых учётных данных'

    store.clearSessionState()

    expect(store.errorMessage).toBe('')
  })

  it('closes the auth form and wipes the login password', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.showAuthForm = true
    store.loginFormData = { username: 'user', password: 'secret', rememberMe: true }

    store.closeAuthForm()

    expect(store.showAuthForm).toBe(false)
    expect(store.loginFormData.password).toBe('')
    expect(store.loginFormData.username).toBe('user')
    expect(store.loginFormData.rememberMe).toBe(true)
  })

  it('closes the auth form and wipes the registration passwords', () => {
    setActivePinia(createPinia())
    const store = useAccountsStore()
    store.showAuthForm = true
    store.registerFormData = { login: 'user', password: 'secret', confirmPassword: 'secret' }

    store.closeAuthForm()

    expect(store.showAuthForm).toBe(false)
    expect(store.registerFormData.login).toBe('user')
    expect(store.registerFormData.password).toBe('')
    expect(store.registerFormData.confirmPassword).toBe('')
  })

  it('resets every accounts field to its initial value', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha')
    const store = useAccountsStore()
    store.isLoading = true
    store.errorMessage = 'boom'
    store.setLogins('Alpha', ['alice'])
    store.loginsError = 'ipc down'
    store.isLoginsLoading = true
    store.selectedUsername = 'alice'
    store.authLoading = true
    store.authError = 'bad credentials'
    store.loginFormData = { username: 'user', password: 'secret', rememberMe: true }
    store.registerFormData = { login: 'user', password: 'secret', confirmPassword: 'secret' }
    store.showAuthForm = true
    store.activeSubTab = 'register'

    store.reset()

    expect(store.isLoading).toBe(false)
    expect(store.errorMessage).toBe('')
    expect(store.logins).toEqual([])
    expect(store.loginsError).toBe('')
    expect(store.isLoginsLoading).toBe(false)
    expect(store.selectedUsername).toBe('')
    expect(store.authLoading).toBe(false)
    expect(store.authError).toBe('')
    expect(store.loginFormData).toEqual({ username: '', password: '', rememberMe: false })
    expect(store.registerFormData).toEqual({
      login: '',
      password: '',
      confirmPassword: '',
    })
    expect(store.showAuthForm).toBe(false)
    expect(store.activeSubTab).toBe('login')
  })

  it('keeps state across accesses within the same pinia', () => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha')
    useAccountsStore().setLogins('Alpha', ['alice'])
    expect(useAccountsStore().logins).toEqual(['alice'])
  })
})
