import type { ReadinessState } from '../types'
import { formatCount, type PluralForms } from './formatters'

type ReadinessNodeId = 'server' | 'java' | 'files' | 'mods'

type ReadinessUiState = ReadinessState | 'checking'

type ReadinessTone = 'success' | 'error' | 'muted' | 'pending'

type ReadinessAction = 'project-settings' | null

export interface ReadinessInput {
  server: ReadinessUiState
  java: ReadinessUiState
  files: ReadinessUiState
  mods: ReadinessUiState
  reasons: Partial<Record<ReadinessNodeId, string>>
  players: number | null
}

export interface ReadinessRingNode {
  id: ReadinessNodeId
  label: string
  state: ReadinessUiState
  reason: string
  tone: ReadinessTone
  isLit: boolean
  action: ReadinessAction
}

export interface Readiness {
  nodes: ReadinessRingNode[]
}

const NODE_ORDER: readonly ReadinessNodeId[] = ['server', 'java', 'files', 'mods']

const NODE_LABELS: Record<ReadinessNodeId, { ready: string; failed: string }> = {
  server: { ready: 'Сервер онлайн', failed: 'Сервер недоступен' },
  java: { ready: 'Java готова', failed: 'Java не готова' },
  files: { ready: 'Файлы на месте', failed: 'Файлы не на месте' },
  mods: { ready: 'Моды проверены', failed: 'Моды не проверены' },
}

const CHECK_FAILED_LABEL = 'Не удалось проверить'
const CHECKING_LABEL = 'Проверка'
const NOT_NEEDED_LABEL = 'Не нужен'

const STATE_TONES: Record<ReadinessUiState, ReadinessTone> = {
  ready: 'success',
  not_ready: 'muted',
  error: 'error',
  checking: 'pending',
  not_needed: 'muted',
}

const nodeTone = (id: ReadinessNodeId, state: ReadinessUiState): ReadinessTone => {
  if (id === 'server' && state === 'not_ready') return 'error'
  return STATE_TONES[state]
}

const FIXABLE_NODE_IDS: ReadonlySet<ReadinessNodeId> = new Set(['java', 'files', 'mods'])

const PLAYER_FORMS: PluralForms = { one: 'игрок', few: 'игрока', many: 'игроков' }

const isFailed = (state: ReadinessUiState): boolean => state === 'not_ready' || state === 'error'

const nodeLabel = (id: ReadinessNodeId, state: ReadinessUiState): string => {
  if (state === 'ready') return NODE_LABELS[id].ready
  if (state === 'not_ready') return NODE_LABELS[id].failed
  if (state === 'error') return CHECK_FAILED_LABEL
  if (state === 'checking') return CHECKING_LABEL
  return NOT_NEEDED_LABEL
}

const nodeReason = (
  id: ReadinessNodeId,
  state: ReadinessUiState,
  reasons: ReadinessInput['reasons'],
): string => {
  if (!isFailed(state)) return ''
  const reason = reasons[id]?.trim() ?? ''
  return reason === '' ? CHECK_FAILED_LABEL : reason
}

const nodeAction = (id: ReadinessNodeId, state: ReadinessUiState): ReadinessAction =>
  isFailed(state) && FIXABLE_NODE_IDS.has(id) ? 'project-settings' : null

const buildNode = (id: ReadinessNodeId, input: ReadinessInput): ReadinessRingNode => {
  const state = input[id]
  return {
    id,
    label: nodeLabel(id, state),
    state,
    reason: nodeReason(id, state, input.reasons),
    tone: nodeTone(id, state),
    isLit: state === 'ready',
    action: nodeAction(id, state),
  }
}

export function buildReadiness(input: ReadinessInput): Readiness {
  return {
    nodes: NODE_ORDER.map((id) => buildNode(id, input)),
  }
}

export function playersLabel(count: number | null): string {
  if (count === null) return ''
  return formatCount(count < 0 ? 0 : count, PLAYER_FORMS)
}
