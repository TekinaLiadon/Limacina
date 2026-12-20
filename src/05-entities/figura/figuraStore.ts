import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { FiguraAvatarEntry } from '@/06-shared'
import { useCoreStore } from '../core/coreStore'

interface FiguraProjectState {
  list: FiguraAvatarEntry[] | null
  selectedName: string | null
}

const EMPTY_PROJECT_STATE: FiguraProjectState = { list: null, selectedName: null }

export const useFiguraStore = defineStore('figura', () => {
  const coreStore = useCoreStore()
  const byProject = ref<Record<string, FiguraProjectState>>({})
  const isListLoading = ref<boolean>(false)
  const listError = ref<string>('')

  const current = computed<FiguraProjectState>(
    () => byProject.value[coreStore.currentProject] ?? EMPTY_PROJECT_STATE,
  )
  const list = computed<FiguraAvatarEntry[] | null>(() => current.value.list)
  const selectedName = computed<string | null>(() => current.value.selectedName)

  function updateProject(project: string, patch: (state: FiguraProjectState) => FiguraProjectState): void {
    byProject.value = { ...byProject.value, [project]: patch(byProject.value[project] ?? EMPTY_PROJECT_STATE) }
  }

  function setList(project: string, entries: FiguraAvatarEntry[]): void {
    updateProject(project, (state) => ({ ...state, list: [...entries] }))
  }

  function select(project: string, name: string | null): void {
    updateProject(project, (state) => ({ ...state, selectedName: name }))
  }

  function reset(project: string): void {
    if (!(project in byProject.value)) return
    const rest = { ...byProject.value }
    delete rest[project]
    byProject.value = rest
  }

  return { list, selectedName, isListLoading, listError, setList, select, reset }
})
