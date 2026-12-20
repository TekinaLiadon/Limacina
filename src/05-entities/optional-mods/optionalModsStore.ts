import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { OptionalModEntry } from '@/06-shared'
import { useCoreStore } from '../core/coreStore'

export const useOptionalModsStore = defineStore('optionalMods', () => {
  const coreStore = useCoreStore()
  const lists = ref<Record<string, OptionalModEntry[]>>({})
  const list = computed<OptionalModEntry[] | null>(() => lists.value[coreStore.currentProject] ?? null)

  function setList(project: string, entries: OptionalModEntry[]): void {
    lists.value = { ...lists.value, [project]: [...entries] }
  }

  function reset(project: string): void {
    if (!(project in lists.value)) return
    const rest = { ...lists.value }
    delete rest[project]
    lists.value = rest
  }

  return { list, setList, reset }
})
