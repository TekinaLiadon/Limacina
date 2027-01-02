import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { ServerStatus } from '@/06-shared'
import { useCoreStore } from '../core/coreStore'

export const useServerStore = defineStore('server', () => {
  const coreStore = useCoreStore()
  const statuses = ref<Record<string, ServerStatus>>({})
  const reachability = ref<Record<string, boolean>>({})

  const serverStatus = computed<ServerStatus | null>(() => statuses.value[coreStore.currentProject] ?? null)
  const isServerReachable = computed<boolean | null>(() => reachability.value[coreStore.currentProject] ?? null)
  const isCurrentServerOffline = computed<boolean>(() =>
    coreStore.isServerBuild && coreStore.isOnlineProject && isServerReachable.value === false
  )

  function setServerStatus(project: string, status: ServerStatus | null): void {
    if (status !== null) {
      statuses.value = { ...statuses.value, [project]: status }
      return
    }
    if (!(project in statuses.value)) return
    const rest = { ...statuses.value }
    delete rest[project]
    statuses.value = rest
  }

  function setReachable(project: string, reachable: boolean | null): void {
    if (reachable !== null) {
      reachability.value = { ...reachability.value, [project]: reachable }
      return
    }
    if (!(project in reachability.value)) return
    const rest = { ...reachability.value }
    delete rest[project]
    reachability.value = rest
  }

  return { serverStatus, isServerReachable, isCurrentServerOffline, setServerStatus, setReachable }
})
