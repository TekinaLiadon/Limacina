import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useDirtySnapshot, type ProjectConfig } from '@/06-shared'
import { useCoreStore } from '../core/coreStore'
import {
  emptyProjectSettingsDraft,
  pickProjectDirtyFields,
  projectSettingsDraftFromConfig,
  type ProjectDirtyField,
  type ProjectDirtySnapshot,
  type ProjectSettingsDraft,
} from './projectSettingsDraft'

export const useProjectSettingsStore = defineStore('projectSettings', () => {
  const coreStore = useCoreStore()
  const config = ref<ProjectSettingsDraft>(emptyProjectSettingsDraft())
  const loadingProjects = ref<Record<string, boolean>>({})
  const loadErrors = ref<Record<string, string>>({})
  const savingProjects = ref<Record<string, boolean>>({})

  const dirtyState = useDirtySnapshot<ProjectDirtySnapshot>(
    (): ProjectDirtySnapshot => pickProjectDirtyFields(config.value),
  )

  const isLoaded = computed<boolean>(() => coreStore.projectConfig !== null)
  const isLoading = computed<boolean>(() => loadingProjects.value[coreStore.currentProject] === true)
  const loadError = computed<string>(() => loadErrors.value[coreStore.currentProject] ?? '')
  const isSaving = computed<boolean>(() => savingProjects.value[coreStore.currentProject] === true)
  const isDirty = computed<boolean>(() => isLoaded.value && dirtyState.isDirty.value)

  watch((): ProjectConfig | null => coreStore.projectConfig, (next: ProjectConfig | null): void => {
    dirtyState.clearBaseline()
    if (next === null) {
      config.value = emptyProjectSettingsDraft()
      return
    }
    config.value = projectSettingsDraftFromConfig(next)
    dirtyState.captureBaseline()
  }, { immediate: true, flush: 'sync' })

  function isFieldDirty(key: ProjectDirtyField): boolean {
    return dirtyState.isFieldDirty(key)
  }

  function isLoadingProject(project: string): boolean {
    return loadingProjects.value[project] === true
  }

  function startLoading(project: string): void {
    loadingProjects.value = { ...loadingProjects.value, [project]: true }
    if (!(project in loadErrors.value)) return
    const errors = { ...loadErrors.value }
    delete errors[project]
    loadErrors.value = errors
  }

  function finishLoading(project: string): void {
    if (!(project in loadingProjects.value)) return
    const rest = { ...loadingProjects.value }
    delete rest[project]
    loadingProjects.value = rest
  }

  function applyError(project: string, message: string): void {
    loadErrors.value = { ...loadErrors.value, [project]: message }
  }

  function startSaving(project: string): void {
    savingProjects.value = { ...savingProjects.value, [project]: true }
  }

  function finishSaving(project: string): void {
    if (!(project in savingProjects.value)) return
    const rest = { ...savingProjects.value }
    delete rest[project]
    savingProjects.value = rest
  }

  return {
    config,
    isLoaded,
    isLoading,
    loadError,
    isSaving,
    isDirty,
    isFieldDirty,
    isLoadingProject,
    startLoading,
    applyError,
    finishLoading,
    startSaving,
    finishSaving,
  }
})
