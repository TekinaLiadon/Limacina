import { watch } from 'vue'
import { useCoreStore, useNotificationStore, useOptionalModsStore } from '@/05-entities'
import { fetchOptionalMods, listenLaunchSteps } from '@/06-shared/api'
import {
  captureProjectScope,
  createSingletonListeners,
  OPTIONAL_SYNC_STEP_IDS,
  reportError,
  type StepEvent,
} from '@/06-shared'

const OPTIONAL_LIST_ERROR = 'Не удалось получить список необязательных модов'
const OPTIONAL_SYNC_WARNING = 'Не удалось синхронизировать необязательные моды'
const SYNC_WARNING_LISTENERS_ERROR = 'Не удалось запустить поток предупреждений о синхронизации необязательных модов'

const syncWarningListeners = createSingletonListeners()
let isProjectWatchStarted = false

export function useOptionalMods(): {
  loadList: () => Promise<void>
  startSyncWarnings: () => Promise<void>
  startProjectSync: () => void
} {
  const coreStore = useCoreStore()
  const optionalModsStore = useOptionalModsStore()
  const notification = useNotificationStore()

  const isListAvailable = (): boolean => {
    const { projectConfig } = coreStore
    return coreStore.isServerBuild && projectConfig?.online === true && projectConfig.modLoader !== 'vanilla'
  }

  const loadList = async (): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    if (!scope.project) return
    try {
      if (!isListAvailable()) {
        optionalModsStore.reset(scope.project)
        return
      }
      const entries = await fetchOptionalMods()
      if (!scope.isCurrent()) return
      optionalModsStore.setList(scope.project, entries)
    } catch (e: unknown) {
      reportError(OPTIONAL_LIST_ERROR, e)
    }
  }

  const handleStepEvent = (event: StepEvent): void => {
    if (event.type !== 'failed' || !OPTIONAL_SYNC_STEP_IDS.has(event.id)) return
    notification.show(OPTIONAL_SYNC_WARNING)
  }

  const startSyncWarnings = async (): Promise<void> => {
    if (syncWarningListeners.isStarted()) return
    try {
      await syncWarningListeners.start(async (track): Promise<void> => {
        track(await listenLaunchSteps(handleStepEvent))
      })
    } catch (e: unknown) {
      reportError(SYNC_WARNING_LISTENERS_ERROR, e)
    }
  }

  const startProjectSync = (): void => {
    if (isProjectWatchStarted) return
    isProjectWatchStarted = true
    watch((): string => coreStore.currentProject, (): void => {
      void loadList()
    })
  }

  return {
    loadList,
    startSyncWarnings,
    startProjectSync,
  }
}
