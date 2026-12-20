import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { nextTick } from 'vue'
import { useCoreStore, useServerStore } from '@/05-entities'
import type { ServerStatus } from '@/06-shared'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig } from '@/test-support/projectScope'

const api = vi.hoisted(() => ({
  getServerStatus: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  getServerStatus: api.getServerStatus,
}))

const OK_INTERVAL_MS = 60_000

describe('useServerStatus', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.resetModules()
    setActivePinia(createPinia())
    api.getServerStatus.mockReset()
    vi.spyOn(console, 'error').mockImplementation(() => {})
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.restoreAllMocks()
  })

  const startSync = async (): Promise<void> => {
    const { useServerStatus } = await import('../useServerStatus')
    useServerStatus().startServerStatusSync()
  }

  const watchProject = async (online: boolean): Promise<void> => {
    seedProjectConfig(useCoreStore(), makeProjectConfig({ online, serverUrl: 'https://example.com' }))
    await nextTick()
    await vi.advanceTimersByTimeAsync(0)
  }

  it('polls the status for an online project', async () => {
    api.getServerStatus.mockResolvedValue({ online: 3, max: 20, version: '1.20.1' })
    await startSync()
    await watchProject(true)

    expect(api.getServerStatus).toHaveBeenCalledTimes(1)
    expect(useServerStore().serverStatus).toEqual({ online: 3, max: 20, version: '1.20.1' })

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS)
    expect(api.getServerStatus).toHaveBeenCalledTimes(2)
  })

  it('stays idle for an offline project', async () => {
    await startSync()
    await watchProject(false)

    expect(api.getServerStatus).not.toHaveBeenCalled()
    expect(useServerStore().serverStatus).toBeNull()
  })

  it('keeps the previous status on an isolated failure', async () => {
    const status: ServerStatus = { online: 1, max: 20, version: '1.20.1' }
    api.getServerStatus.mockResolvedValueOnce(status)
    api.getServerStatus.mockRejectedValueOnce(new Error('timeout'))
    await startSync()
    await watchProject(true)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)

    expect(api.getServerStatus).toHaveBeenCalledTimes(2)
    expect(useServerStore().serverStatus).toEqual(status)
  })

  it('clears the status after three consecutive failures', async () => {
    api.getServerStatus.mockResolvedValueOnce({ online: 5, max: 20, version: '1.20.1' })
    api.getServerStatus.mockRejectedValue(new Error('down'))
    await startSync()
    await watchProject(true)
    expect(useServerStore().serverStatus).not.toBeNull()

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS)
    expect(useServerStore().serverStatus).not.toBeNull()

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(useServerStore().serverStatus).not.toBeNull()

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 4)

    expect(api.getServerStatus).toHaveBeenCalledTimes(4)
    expect(useServerStore().serverStatus).toBeNull()
  })

  it('backs off exponentially up to the cap', async () => {
    api.getServerStatus.mockRejectedValue(new Error('down'))
    await startSync()
    await watchProject(true)
    expect(api.getServerStatus).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2 - 1)
    expect(api.getServerStatus).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(api.getServerStatus).toHaveBeenCalledTimes(2)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 4 - 1)
    expect(api.getServerStatus).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(api.getServerStatus).toHaveBeenCalledTimes(3)
  })

  it('stops polling when the project goes offline', async () => {
    api.getServerStatus.mockResolvedValue({ online: 3, max: 20, version: '1.20.1' })
    await startSync()
    await watchProject(true)
    expect(api.getServerStatus).toHaveBeenCalledTimes(1)

    await watchProject(false)
    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 20)

    expect(api.getServerStatus).toHaveBeenCalledTimes(1)
    expect(useServerStore().serverStatus).toBeNull()
  })

  interface RefreshableServerStatus {
    startServerStatusSync: () => void
    refreshServerStatus: () => Promise<void>
  }

  const useRefreshable = async (): Promise<RefreshableServerStatus> => {
    const { useServerStatus } = await import('../useServerStatus')
    return useServerStatus() as RefreshableServerStatus
  }

  it('refreshes the status on demand and writes it to the store', async () => {
    api.getServerStatus.mockResolvedValue({ online: 7, max: 20, version: '1.20.1' })
    const { refreshServerStatus } = await useRefreshable()

    await refreshServerStatus()

    expect(api.getServerStatus).toHaveBeenCalledTimes(1)
    expect(useServerStore().serverStatus).toEqual({ online: 7, max: 20, version: '1.20.1' })
  })

  it('does not start a second refresh while the first is pending', async () => {
    let resolveStatus: (status: ServerStatus) => void = () => {}
    api.getServerStatus.mockReturnValueOnce(new Promise<ServerStatus>((resolve) => {
      resolveStatus = resolve
    }))
    const { refreshServerStatus } = await useRefreshable()

    const first = refreshServerStatus()
    const second = refreshServerStatus()

    expect(api.getServerStatus).toHaveBeenCalledTimes(1)

    resolveStatus({ online: 2, max: 10, version: '1.20.1' })
    await first
    await second
  })

  it('keeps the poll running after a manual refresh', async () => {
    api.getServerStatus.mockResolvedValue({ online: 3, max: 20, version: '1.20.1' })
    const { startServerStatusSync, refreshServerStatus } = await useRefreshable()
    startServerStatusSync()
    await watchProject(true)
    expect(api.getServerStatus).toHaveBeenCalledTimes(1)

    await refreshServerStatus()
    expect(api.getServerStatus).toHaveBeenCalledTimes(2)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS)
    expect(api.getServerStatus).toHaveBeenCalledTimes(3)
  })
})
