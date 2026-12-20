import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { applyUpdateCmd, getLauncherVersions } from '@/06-shared/api'
import { useCoreStore, useNotificationStore } from '@/05-entities'
import type { UpdateInfo } from '@/06-shared'
import { useLauncherUpdate } from '../useLauncherUpdate'
import { withSetup } from '@/test-support/withSetup'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  applyUpdateCmd: vi.fn(),
  getLauncherVersions: vi.fn(),
}))

const makeVersion = (version: string): UpdateInfo => ({ version })

describe('useLauncherUpdate', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(getLauncherVersions).mockReset()
    vi.mocked(applyUpdateCmd).mockReset()
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  const setupUpdate = (): ReturnType<typeof useLauncherUpdate> => {
    const { result } = withSetup(() => useLauncherUpdate())
    return result
  }

  it('loads the versions on mount and selects the current one', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])

    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))

    expect(update.currentVersion.value).toBe('1.2.3')
    expect(update.selectedVersion.value).toBe('1.2.3')
    expect(update.isApplyDisabled.value).toBe(true)
    expect(update.isLoading.value).toBe(false)
  })

  it('shows the load error and recovers on retry', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockRejectedValueOnce(new Error('network down'))
    vi.mocked(getLauncherVersions).mockResolvedValueOnce([makeVersion('1.3.0')])

    const update = setupUpdate()
    await vi.waitFor(() => expect(update.loadError.value).toBe('network down'))

    await update.retryLoad()

    expect(update.loadError.value).toBe('')
    expect(update.versions.value).toEqual([makeVersion('1.3.0')])
    expect(update.selectedVersion.value).toBe('1.2.3')
  })

  it('keeps the selected version across a retry', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])

    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    await update.retryLoad()

    expect(update.versions.value).toHaveLength(2)
    expect(update.selectedVersion.value).toBe('1.3.0')
  })

  it('drops a stale version list after a retry supersedes the first load', async () => {
    useCoreStore().version = '1.2.3'
    let releaseFirst: (list: UpdateInfo[]) => void = () => {}
    vi.mocked(getLauncherVersions)
      .mockImplementationOnce(
        () =>
          new Promise<UpdateInfo[]>((resolve) => {
            releaseFirst = resolve
          }),
      )
      .mockResolvedValueOnce([makeVersion('2.0.0')])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.isLoading.value).toBe(true))

    await update.retryLoad()
    expect(update.versions.value).toEqual([makeVersion('2.0.0')])

    releaseFirst([makeVersion('0.9.0')])
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })

    expect(update.versions.value).toEqual([makeVersion('2.0.0')])
    expect(update.selectedVersion.value).toBe('1.2.3')
    expect(update.isLoading.value).toBe(false)
  })

  it('enables the apply action for another version', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])

    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    expect(update.isApplyDisabled.value).toBe(false)
  })

  it('applies the selected version after confirmation', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])
    vi.mocked(applyUpdateCmd).mockResolvedValue(undefined)
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    const pending = update.handleApplyVersion()
    useNotificationStore().resolvePopup(true)
    await pending

    expect(applyUpdateCmd).toHaveBeenCalledWith('1.3.0')
    expect(useNotificationStore().message).toBe('Установлена версия v1.3.0, лаунчер перезапускается...')
    expect(update.isApplying.value).toBe(false)
  })

  it('asks to update when the target is newer than the running version', async () => {
    useCoreStore().version = '1.2.9'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.9'), makeVersion('1.2.10')])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.2.10')

    const pending = update.handleApplyVersion()
    expect(useNotificationStore().popupMessage).toBe(
      'Обновить лаунчер на версию v1.2.10? Лаунчер перезапустится.',
    )
    useNotificationStore().resolvePopup(false)
    await pending

    expect(applyUpdateCmd).not.toHaveBeenCalled()
    expect(update.isApplying.value).toBe(false)
  })

  it('asks to roll back when the target is older than the running version', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.2'), makeVersion('1.2.3')])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.2.2')

    const pending = update.handleApplyVersion()
    expect(useNotificationStore().popupMessage).toBe(
      'Откатить лаунчер на версию v1.2.2? Лаунчер перезапустится.',
    )
    useNotificationStore().resolvePopup(false)
    await pending

    expect(applyUpdateCmd).not.toHaveBeenCalled()
    expect(update.isApplying.value).toBe(false)
  })

  it('asks to update when the target prerelease has a newer base version', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([
      makeVersion('1.2.3'),
      makeVersion('1.2.4-rc.1'),
    ])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.2.4-rc.1')

    const pending = update.handleApplyVersion()
    expect(useNotificationStore().popupMessage).toBe(
      'Обновить лаунчер на версию v1.2.4-rc.1? Лаунчер перезапустится.',
    )
    useNotificationStore().resolvePopup(false)
    await pending

    expect(applyUpdateCmd).not.toHaveBeenCalled()
  })

  it('asks to update when the target release succeeds the running prerelease', async () => {
    useCoreStore().version = '1.2.4-rc.1'
    vi.mocked(getLauncherVersions).mockResolvedValue([
      makeVersion('1.2.4-rc.1'),
      makeVersion('1.2.4'),
    ])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.2.4')

    const pending = update.handleApplyVersion()
    expect(useNotificationStore().popupMessage).toBe(
      'Обновить лаунчер на версию v1.2.4? Лаунчер перезапустится.',
    )
    useNotificationStore().resolvePopup(false)
    await pending

    expect(applyUpdateCmd).not.toHaveBeenCalled()
  })

  it('does not apply when the confirmation is declined', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    const pending = update.handleApplyVersion()
    useNotificationStore().resolvePopup(false)
    await pending

    expect(applyUpdateCmd).not.toHaveBeenCalled()
    expect(update.isApplying.value).toBe(false)
  })

  it('shows the error when the update fails', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])
    vi.mocked(applyUpdateCmd).mockRejectedValue(new Error('signature mismatch'))
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    const pending = update.handleApplyVersion()
    useNotificationStore().resolvePopup(true)
    await pending

    expect(useNotificationStore().message).toBe('signature mismatch')
    expect(update.isApplying.value).toBe(false)
  })

  it('resets isApplying when the backend apply times out', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3'), makeVersion('1.3.0')])
    vi.mocked(applyUpdateCmd).mockRejectedValue(
      new Error('Ошибка обновления: Скачивание обновления прервано: истекло время ожидания'),
    )
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    const pending = update.handleApplyVersion()
    useNotificationStore().resolvePopup(true)
    await pending

    expect(useNotificationStore().message).toBe(
      'Ошибка обновления: Скачивание обновления прервано: истекло время ожидания',
    )
    expect(update.isApplying.value).toBe(false)
  })

  it('skips the apply for the running version without asking', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockResolvedValue([makeVersion('1.2.3')])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(1))

    await update.handleApplyVersion()

    expect(applyUpdateCmd).not.toHaveBeenCalled()
  })

  it('disables the apply when the version list is empty even after an earlier selection', async () => {
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions)
      .mockResolvedValueOnce([makeVersion('1.2.3'), makeVersion('1.3.0')])
      .mockResolvedValueOnce([])
    const update = setupUpdate()
    await vi.waitFor(() => expect(update.versions.value).toHaveLength(2))
    update.selectVersion('1.3.0')

    await update.retryLoad()

    expect(update.versions.value).toEqual([])
    expect(update.isApplyDisabled.value).toBe(true)
  })
})
