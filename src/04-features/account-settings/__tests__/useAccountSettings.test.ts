import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { changePassword, getSessionInfo } from '@/06-shared/api'
import {
  useAccountsStore,
  useCoreStore,
  useNotificationStore,
} from '@/05-entities'
import type { SessionInfo } from '@/06-shared'
import { useAccountSettings } from '../useAccountSettings'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig, setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  changePassword: vi.fn(),
  getSessionInfo: vi.fn(),
}))

const makeSession = (username: string): SessionInfo => ({ uuid: 'u-1', username })

const fillForm = (settings: ReturnType<typeof useAccountSettings>): void => {
  settings.oldPassword.value = 'oldpassword'
  settings.newPassword.value = 'newpassword'
  settings.confirmPassword.value = 'newpassword'
}

describe('useAccountSettings', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(changePassword).mockReset()
    vi.mocked(getSessionInfo).mockReset()
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('derives the username and the offline flag from the stores', () => {
    const core = useCoreStore()
    const accounts = useAccountsStore()
    accounts.session = makeSession('alice')
    seedProjectConfig(core, makeProjectConfig({ online: false }))
    const settings = useAccountSettings()

    expect(settings.username.value).toBe('alice')
    expect(settings.isOffline.value).toBe(true)
  })

  it('disables the submit for an offline project even with a valid form', () => {
    const core = useCoreStore()
    seedProjectConfig(core, makeProjectConfig({ online: false }))
    const settings = useAccountSettings()
    settings.oldPassword.value = 'oldpassword'
    settings.newPassword.value = 'newpassword'
    settings.confirmPassword.value = 'newpassword'

    expect(settings.isFormValid.value).toBe(true)
    expect(settings.isSubmitDisabled.value).toBe(true)
  })

  it('enables the submit for an online project only with a valid form', () => {
    const core = useCoreStore()
    seedProjectConfig(core, makeProjectConfig({ online: true }))
    const settings = useAccountSettings()

    expect(settings.isSubmitDisabled.value).toBe(true)

    settings.oldPassword.value = 'oldpassword'
    settings.newPassword.value = 'newpassword'
    settings.confirmPassword.value = 'newpassword'

    expect(settings.isSubmitDisabled.value).toBe(false)
  })

  it('treats an empty confirmation as matching', () => {
    const settings = useAccountSettings()
    settings.newPassword.value = 'newpassword'

    expect(settings.passwordsMatch.value).toBe(true)

    settings.confirmPassword.value = 'different'
    expect(settings.passwordsMatch.value).toBe(false)
  })

  it('rejects a new password equal to the old one', () => {
    const settings = useAccountSettings()
    settings.oldPassword.value = 'samepassword'
    settings.newPassword.value = 'samepassword'

    expect(settings.isSamePassword.value).toBe(true)
    expect(settings.isFormValid.value).toBe(false)
  })

  it('requires both passwords to reach the minimum length', () => {
    const settings = useAccountSettings()
    settings.oldPassword.value = 'short'
    settings.newPassword.value = 'short'
    settings.confirmPassword.value = 'short'

    expect(settings.isFormValid.value).toBe(false)

    settings.oldPassword.value = 'oldpassword'
    settings.newPassword.value = 'newpassword'
    expect(settings.isFormValid.value).toBe(false)

    settings.confirmPassword.value = 'newpassword'
    expect(settings.isFormValid.value).toBe(true)
  })

  it('does not submit an invalid form', async () => {
    const settings = useAccountSettings()

    await settings.handleChangePassword()

    expect(changePassword).not.toHaveBeenCalled()
  })

  it('changes the password, refreshes the session and resets the form', async () => {
    const core = useCoreStore()
    const accounts = useAccountsStore()
    setProjectScope(core, 'proj')
    accounts.session = makeSession('alice')
    vi.mocked(changePassword).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockResolvedValue(makeSession('alice'))
    const settings = useAccountSettings()
    fillForm(settings)

    await settings.handleChangePassword()

    expect(changePassword).toHaveBeenCalledWith('proj', 'oldpassword', 'newpassword')
    expect(accounts.session).toEqual(makeSession('alice'))
    expect(accounts.isLoggedIn).toBe(true)
    expect(useNotificationStore().message).toBe('Пароль изменён')
    expect(settings.oldPassword.value).toBe('')
    expect(settings.newPassword.value).toBe('')
    expect(settings.confirmPassword.value).toBe('')
    expect(settings.isChanging.value).toBe(false)
  })

  it('surfaces the change error and skips the session refresh', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    vi.mocked(changePassword).mockRejectedValue(new Error('wrong old password'))
    const settings = useAccountSettings()
    fillForm(settings)

    await settings.handleChangePassword()

    expect(settings.errorMessage.value).toBe('wrong old password')
    expect(getSessionInfo).not.toHaveBeenCalled()
    expect(settings.isChanging.value).toBe(false)
  })

  it('still notifies when the session refresh fails after the change', async () => {
    const core = useCoreStore()
    const accounts = useAccountsStore()
    setProjectScope(core, 'proj')
    accounts.session = makeSession('alice')
    vi.mocked(changePassword).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockRejectedValue(new Error('ipc down'))
    const settings = useAccountSettings()
    fillForm(settings)

    await settings.handleChangePassword()

    expect(useNotificationStore().message).toBe('Пароль изменён')
    expect(settings.oldPassword.value).toBe('')
    expect(accounts.session).toEqual(makeSession('alice'))
  })

  it('does not apply the refreshed session when the project changed during the refresh', async () => {
    const core = useCoreStore()
    const accounts = useAccountsStore()
    setProjectScope(core, 'proj')
    accounts.applySession(makeSession('alice'))
    vi.mocked(changePassword).mockResolvedValue(undefined)
    vi.mocked(getSessionInfo).mockImplementation(async () => {
      setProjectScope(core, 'other')
      return { uuid: 'u-2', username: 'bob' }
    })
    const settings = useAccountSettings()
    fillForm(settings)

    await settings.handleChangePassword()

    expect(accounts.session).toEqual(makeSession('alice'))
    expect(accounts.isLoggedIn).toBe(true)
    expect(settings.isChanging.value).toBe(false)
  })

  it('skips the session refresh and the toast when the project changed during the change', async () => {
    const core = useCoreStore()
    const accounts = useAccountsStore()
    setProjectScope(core, 'proj')
    accounts.session = makeSession('alice')
    vi.mocked(changePassword).mockImplementation(async () => {
      setProjectScope(core, 'other')
    })
    const settings = useAccountSettings()
    fillForm(settings)

    await settings.handleChangePassword()

    expect(getSessionInfo).not.toHaveBeenCalled()
    expect(useNotificationStore().message).toBe('')
    expect(settings.isChanging.value).toBe(false)
  })
})
