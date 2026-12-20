import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { useCoreStore } from '../core/coreStore'

export const useModrinthUpdatesStore = defineStore('modrinthUpdates', () => {
  const coreStore = useCoreStore()
  const counts = ref<Record<string, number>>({})
  const updateCount = computed<number>(() => counts.value[coreStore.currentProject] ?? 0)

  function setCount(project: string, count: number): void {
    counts.value = { ...counts.value, [project]: count }
  }

  function reset(project: string): void {
    if (!(project in counts.value)) return
    const rest = { ...counts.value }
    delete rest[project]
    counts.value = rest
  }

  return { updateCount, setCount, reset }
})
