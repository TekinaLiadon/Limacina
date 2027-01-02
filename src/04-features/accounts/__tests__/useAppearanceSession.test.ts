import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { authLogins, authRefresh, getSessionInfo } from '@/06-shared/api'
import { useAccountsStore, useCoreStore } from '@/05-entities'
import { useAppearanceSession } from '../useAppearanceSession'
import { withSetup } from '@/test-support/withSetup'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig, setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  getSessionInfo: vi.fn(),
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  reportError: vi.fn(),
}))

describe('useAppearanceSession', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(authLogins).mockReset().mockResolvedValue([])
    vi.mocked(authRefresh).mockReset().mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockReset().mockResolvedValue(null)
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: true }))
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  const setupSession = (): ReturnType<typeof useAppearanceSession> => {
    const { result } = withSetup(() => useAppearanceSession())
    return result
  }

  it('restores the backend session with the saved login when the store is empty', async () => {
    vi.mocked(getSessionInfo)
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ uuid: 'u-1', username: 'alice' })
    vi.mocked(authLogins).mockResolvedValue(['alice'])

    const session = setupSession()
    await vi.waitFor(() => expect(session.isAvailable.value).toBe(true))

    expect(authRefresh).toHaveBeenCalledWith('proj', 'alice')
    expect(useAccountsStore().session).toEqual({ uuid: 'u-1', username: 'alice' })
    expect(session.isLoading.value).toBe(false)
    expect(session.errorMessage.value).toBe('')
  })

  it('uses an existing backend session without refreshing', async () => {
    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'alice' })

    const session = setupSession()
    await vi.waitFor(() => expect(session.isAvailable.value).toBe(true))

    expect(authRefresh).not.toHaveBeenCalled()
    expect(authLogins).not.toHaveBeenCalled()
  })

  it('stays available without touching auth in an offline project', async () => {
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online: false }))

    const session = setupSession()
    await Promise.resolve()

    expect(session.isAvailable.value).toBe(true)
    expect(session.isLoading.value).toBe(false)
    expect(getSessionInfo).not.toHaveBeenCalled()
    expect(authRefresh).not.toHaveBeenCalled()
  })

  it('shows an error and hides the content when the session cannot be restored, then retries', async () => {
    vi.mocked(getSessionInfo)
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ uuid: 'u-1', username: 'alice' })
    vi.mocked(authLogins).mockResolvedValue(['alice'])
    vi.mocked(authRefresh)
      .mockRejectedValueOnce({ code: 'auth_server', message: 'Токен истёк' })
      .mockResolvedValueOnce(undefined)

    const session = setupSession()
    await vi.waitFor(() => expect(session.errorMessage.value).toBe('Токен истёк'))

    expect(session.isAvailable.value).toBe(false)
    expect(session.isLoading.value).toBe(false)

    await session.retry()
    expect(session.isAvailable.value).toBe(true)
    expect(session.errorMessage.value).toBe('')
  })

  it('shows the login notice state without an error when no logins exist', async () => {
    const session = setupSession()
    await vi.waitFor(() => expect(session.isLoading.value).toBe(false))

    expect(session.isAvailable.value).toBe(false)
    expect(session.errorMessage.value).toBe('')
    expect(authRefresh).not.toHaveBeenCalled()
  })

  it('re-restores the session when the project changes', async () => {
    const core = useCoreStore()
    const accounts = useAccountsStore()
    setProjectScope(core, 'proj', ['proj', 'other'])
    accounts.applySession({ uuid: 'u-1', username: 'alice' })
    accounts.setLogins('other', ['bob'])
    const session = setupSession()
    await Promise.resolve()

    vi.mocked(getSessionInfo)
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ uuid: 'u-2', username: 'bob' })
    vi.mocked(authRefresh).mockResolvedValue(undefined)

    core.applyProjectSwitch('other', makeProjectConfig({ projectName: 'other' }))
    accounts.clearSessionState()
    accounts.reset()
    accounts.setLogins('other', ['bob'])

    await vi.waitFor(() => expect(authRefresh).toHaveBeenCalledWith('other', 'bob'))
    expect(session.isAvailable.value).toBe(true)
  })
})
