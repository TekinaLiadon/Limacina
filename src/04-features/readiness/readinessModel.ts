import {
  buildReadiness,
  type ProjectConfig,
  type Readiness,
  type ReadinessInput,
  type ReadinessNode,
  type ServerStatus,
} from '@/06-shared'
import type { ReadinessNodes } from './useReadiness'

type ReadinessUiState = ReadinessInput['server']

export interface ReadinessSources {
  isServerBuild: boolean
  isOfflineProject: boolean
  isServerOffline: boolean
  isServerReachable: boolean | null
  serverStatus: ServerStatus | null
  projectConfig: ProjectConfig | null
  nodes: ReadinessNodes | null
  isChecking: boolean
  errorMessage: string
}

const nodeState = (
  node: ReadinessNode | undefined,
  isChecking: boolean,
  errorMessage: string,
): ReadinessUiState => {
  if (isChecking) return 'checking'
  if (node !== undefined) return node.state
  return errorMessage !== '' ? 'error' : 'checking'
}

const serverState = (sources: ReadinessSources): ReadinessUiState => {
  if (!sources.isServerBuild || sources.isOfflineProject) return 'not_needed'
  if (sources.isServerOffline) return 'not_ready'
  if (sources.isServerReachable === true) return 'ready'
  return 'checking'
}

const modsState = (sources: ReadinessSources): ReadinessUiState => {
  const isModlessSingleProfile =
    sources.isOfflineProject && sources.projectConfig?.modLoader === 'vanilla'
  if (isModlessSingleProfile) return 'not_needed'
  return nodeState(sources.nodes?.mods, sources.isChecking, sources.errorMessage)
}

export function buildReadinessModel(sources: ReadinessSources): Readiness {
  const { nodes, isChecking, errorMessage } = sources
  return buildReadiness({
    server: serverState(sources),
    java: nodeState(nodes?.java, isChecking, errorMessage),
    files: nodeState(nodes?.files, isChecking, errorMessage),
    mods: modsState(sources),
    reasons: {
      server: sources.isServerOffline ? 'Сервер недоступен' : '',
      java: nodes?.java.reason ?? errorMessage,
      files: nodes?.files.reason ?? errorMessage,
      mods: nodes?.mods.reason ?? errorMessage,
    },
    players: sources.serverStatus?.online ?? null,
  })
}
