import { useCoreStore, useProjectSettingsStore } from '@/05-entities'
import { getErrorMessage, loadSettingsProject } from '@/06-shared/api'
import { runScopedAction, type ProjectConfig } from '@/06-shared'

export async function loadProjectConfig(project: string, force: boolean = false): Promise<boolean> {
  if (!project) return false
  const coreStore = useCoreStore()
  const store = useProjectSettingsStore()
  if (!force) {
    if (coreStore.hasProjectConfig(project)) return true
    if (store.isLoadingProject(project)) return false
  }

  store.startLoading(project)
  const loaded = await runScopedAction({
    errorMessage: 'Не удалось загрузить настройки проекта',
    onError: (e: unknown): void => {
      coreStore.dropProjectConfig(project)
      store.applyError(project, getErrorMessage(e))
    },
    run: (): Promise<ProjectConfig> => loadSettingsProject(project),
    apply: (config: ProjectConfig): boolean => {
      coreStore.setProjectConfig(config)
      return true
    },
  })
  store.finishLoading(project)
  return loaded ?? false
}
