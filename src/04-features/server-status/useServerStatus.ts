import { ref, type Ref } from 'vue'
import { useCoreStore, useServerStore } from '@/05-entities'
import { getServerStatus } from '@/06-shared/api'
import type { BackoffPoller, ServerStatus } from '@/06-shared'
import { createServerPoller } from '../server-polling/createServerPoller'

const OK_INTERVAL_MS = 60_000

let poller: BackoffPoller | null = null
let refreshPromise: Promise<void> | null = null

const isRefreshing = ref<boolean>(false)

export function useServerStatus(): {
  startServerStatusSync: () => void
  refreshServerStatus: () => Promise<void>
  isRefreshing: Ref<boolean>
} {
  const coreStore = useCoreStore()
  const serverStore = useServerStore()

  if (poller === null) {
    poller = createServerPoller<ServerStatus>({
      okIntervalMs: OK_INTERVAL_MS,
      fetch: getServerStatus,
      applySuccess: (status: ServerStatus): void => {
        serverStore.setServerStatus(coreStore.currentProject, status)
      },
      applyIdle: (): void => {
        serverStore.setServerStatus(coreStore.currentProject, null)
      },
      onFailureStreak: (): void => {
        serverStore.setServerStatus(coreStore.currentProject, null)
      },
    })
  }

  const refreshServerStatus = (): Promise<void> => {
    if (refreshPromise !== null) return refreshPromise
    const project = coreStore.currentProject
    isRefreshing.value = true
    const request = getServerStatus()
      .then((status: ServerStatus): void => {
        serverStore.setServerStatus(project, status)
      })
      .catch((): void => {
        serverStore.setServerStatus(project, null)
      })
      .finally((): void => {
        refreshPromise = null
        isRefreshing.value = false
      })
    refreshPromise = request
    return request
  }

  return {
    startServerStatusSync: poller.startSync,
    refreshServerStatus,
    isRefreshing,
  }
}
