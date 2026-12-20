import { onMounted, onScopeDispose, ref, watch, type Ref } from 'vue'
import { useCoreStore } from '@/05-entities'
import { getErrorMessage, getLaunchReadiness } from '@/06-shared/api'
import {
  reportError,
  useAsyncRaceGuard,
  type LaunchReadiness,
  type ReadinessNode,
} from '@/06-shared'


export interface ReadinessNodes {
  java: ReadinessNode
  files: ReadinessNode
  mods: ReadinessNode
}

export interface ReadinessApi {
  nodes: Ref<ReadinessNodes | null>
  isChecking: Ref<boolean>
  errorMessage: Ref<string>
  check: () => Promise<void>
  reset: () => void
}

const nodes = ref<ReadinessNodes | null>(null)
const isChecking = ref<boolean>(false)
const errorMessage = ref<string>('')
const guard = useAsyncRaceGuard()
let busy = false

const toNodes = (readiness: LaunchReadiness): ReadinessNodes => ({
  java: readiness.java,
  files: readiness.files,
  mods: readiness.mods,
})

export function useReadiness(): ReadinessApi {
  const coreStore = useCoreStore()

  const run = async (): Promise<void> => {
    const generation = guard.next()
    let belongsToCurrentProject = true
    busy = true
    isChecking.value = true
    errorMessage.value = ''
    try {
      const readiness = await getLaunchReadiness()
      belongsToCurrentProject = readiness.project === coreStore.currentProject
      if (guard.isCurrent(generation) && belongsToCurrentProject) nodes.value = toNodes(readiness)
    } catch (e: unknown) {
      if (!guard.isCurrent(generation)) return
      reportError('Не удалось проверить готовность к запуску', e)
      errorMessage.value = getErrorMessage(e)
    } finally {
      if (guard.isCurrent(generation)) {
        busy = false
        if (belongsToCurrentProject) isChecking.value = false
      }
    }
  }

  const check = async (): Promise<void> => {
    if (busy) return
    await run()
  }

  const reset = (): void => {
    guard.cancel()
    busy = false
    nodes.value = null
    isChecking.value = true
    errorMessage.value = ''
  }

  onMounted(() => {
    void check()
  })

  onScopeDispose(() => {
    reset()
  })

  watch(
    () => coreStore.currentProject,
    () => {
      reset()
      void run()
    },
  )

  return { nodes, isChecking, errorMessage, check, reset }
}
