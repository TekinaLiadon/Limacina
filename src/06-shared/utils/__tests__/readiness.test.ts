import { assert, check, constant, constantFrom, nat, oneof, property, record, string } from 'fast-check'
import { describe, expect, it } from 'vitest'
import { buildReadiness, playersLabel, type Readiness, type ReadinessInput } from '../readiness'

const NODE_IDS = ['server', 'java', 'files', 'mods'] as const
type NodeId = (typeof NODE_IDS)[number]
type UiState = ReadinessInput['server']
type RingNode = Readiness['nodes'][number]

const readinessInput = (
  states: Record<NodeId, UiState>,
  reasons: Partial<Record<NodeId, string>> = {},
  players: number | null = null,
): ReadinessInput => ({
  server: states.server,
  java: states.java,
  files: states.files,
  mods: states.mods,
  reasons,
  players,
})

const allStates = (state: UiState): Record<NodeId, UiState> => ({
  server: state,
  java: state,
  files: state,
  mods: state,
})

const nodeById = (ring: Readiness, id: string): RingNode => {
  const node = ring.nodes.find((item) => item.id === id)
  if (node === undefined) throw new Error(`в кольце нет узла ${id}`)
  return node
}

const expectRingClosed = (ring: Readiness): void => {
  expect(ring.nodes.map((node) => node.id)).toEqual([...NODE_IDS])
}

const expectNodeReasons = (ring: Readiness): void => {
  for (const node of ring.nodes) {
    const reason = node.reason ?? ''
    if (node.state === 'not_ready' || node.state === 'error') {
      expect(reason.trim()).not.toBe('')
      continue
    }
    if (node.state === 'ready' || node.state === 'not_needed') {
      expect(reason.trim()).toBe('')
    }
  }
}

const expectUnreadyNodesDark = (ring: Readiness): void => {
  for (const node of ring.nodes) {
    if (node.state !== 'error' && node.state !== 'not_ready') continue
    expect(node.isLit).toBe(false)
    expect(node.tone).not.toBe('success')
  }
}

const playerWord = (count: number): string => {
  const mod10 = count % 10
  const mod100 = count % 100
  if (mod10 === 1 && mod100 !== 11) return 'игрок'
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return 'игрока'
  return 'игроков'
}

const expectPlayersLabelOf = (label: (count: number | null) => string, count: number | null): void => {
  const text = label(count)
  if (count === null) {
    expect(text).toBe('')
    return
  }
  expect(text.endsWith(` ${playerWord(count)}`)).toBe(true)
}

const expectPlayersLabel = (count: number | null): void => expectPlayersLabelOf(playersLabel, count)

const UI_STATE = constantFrom<UiState>('ready', 'not_ready', 'error', 'not_needed', 'checking')
const REASON = oneof(
  constant(''),
  string({ minLength: 1 }).map((value) => (value.trim() === '' ? 'причина' : value)),
)
const STATES = record({ server: UI_STATE, java: UI_STATE, files: UI_STATE, mods: UI_STATE })
const REASONS = record({ server: REASON, java: REASON, files: REASON, mods: REASON })
const PLAYERS = oneof(nat(), constant(null))
const INPUT = record({ states: STATES, reasons: REASONS, players: PLAYERS }).map(({ states, reasons, players }) =>
  readinessInput(states, reasons, players),
)

const swapFirstNodes = (ring: Readiness): Readiness => {
  const [first, second, ...rest] = ring.nodes
  if (first === undefined || second === undefined) return ring
  return { ...ring, nodes: [second, first, ...rest] }
}

const emptyFirstReason = (ring: Readiness): Readiness => {
  const [first] = ring.nodes
  if (first === undefined) return ring
  return {
    ...ring,
    nodes: ring.nodes.map((node) => (node === first ? { ...node, state: 'not_ready', reason: '' } : node)),
  }
}

const lightFirstError = (ring: Readiness): Readiness => {
  const [first] = ring.nodes
  if (first === undefined) return ring
  return {
    ...ring,
    nodes: ring.nodes.map((node) => (node === first ? { ...node, state: 'error', isLit: true, tone: 'success' } : node)),
  }
}

describe('buildReadiness: примеры TC-20, TC-21, TC-22, TC-49', () => {
  it('TC-20 при всех готовых узлах горят все узлы', () => {
    const ring = buildReadiness(readinessInput(allStates('ready')))

    expect(ring.nodes).toHaveLength(NODE_IDS.length)
    expect(ring.nodes.every((node) => node.isLit)).toBe(true)
  })

  it('TC-21 при ошибке Java узел получает тон ошибки и причину, остальные узлы не меняются', () => {
    const baseline = buildReadiness(readinessInput(allStates('ready')))
    const ring = buildReadiness(readinessInput({ ...allStates('ready'), java: 'error' }, { java: 'Java не найдена' }))

    expect(nodeById(ring, 'java').tone).toBe('error')
    expect(nodeById(ring, 'java').reason).toBe('Java не найдена')
    for (const id of ['server', 'files', 'mods'] as const) {
      expect(nodeById(ring, id)).toEqual(nodeById(baseline, id))
    }
  })

  it('TC-5 неготовый узел muted, error error, узел сервера при недоступном сервере error', () => {
    const ring = buildReadiness(
      readinessInput(
        { server: 'not_ready', java: 'not_ready', files: 'error', mods: 'checking' },
        { server: 'Сервер недоступен', java: 'Файлы не установлены', files: 'Нет ответа' },
      ),
    )
    expect(nodeById(ring, 'server').tone).toBe('error')
    expect(nodeById(ring, 'java').tone).toBe('muted')
    expect(nodeById(ring, 'files').tone).toBe('error')
    expect(nodeById(ring, 'mods').tone).toBe('pending')
  })

  it('TC-21 пустую причину неготового узла заменяет общей подписью', () => {
    const ring = buildReadiness(
      readinessInput({ ...allStates('ready'), server: 'not_ready', java: 'error' }, { server: '', java: '' }),
    )

    expect(nodeById(ring, 'server').reason).toBe('Не удалось проверить')
    expect(nodeById(ring, 'java').reason).toBe('Не удалось проверить')
  })

  it('TC-22 при недоступном сервере узел сервера получает причину', () => {
    const ring = buildReadiness(
      readinessInput({ ...allStates('ready'), server: 'not_ready' }, { server: 'Сервер недоступен' }),
    )

    expect(nodeById(ring, 'server').reason).toBe('Сервер недоступен')
  })

  it('TC-22 у ненужного узла модов состояние not_needed', () => {
    const ring = buildReadiness(readinessInput({ ...allStates('ready'), mods: 'not_needed' }))

    expect(nodeById(ring, 'mods').state).toBe('not_needed')
  })

  it('TC-49 неготовые Java, файлы и моды ведут в настройки проекта, готовые узлы без действия', () => {
    const ring = buildReadiness(
      readinessInput({ server: 'ready', java: 'not_ready', files: 'error', mods: 'not_ready' }),
    )

    expect(nodeById(ring, 'java').action).toBe('project-settings')
    expect(nodeById(ring, 'files').action).toBe('project-settings')
    expect(nodeById(ring, 'mods').action).toBe('project-settings')
    expect(nodeById(ring, 'server').action).toBeNull()

    const ready = buildReadiness(readinessInput(allStates('ready')))
    expect(ready.nodes.every((node) => node.action === null)).toBe(true)

    const singleProfile = buildReadiness(readinessInput({ ...allStates('ready'), mods: 'not_needed' }))
    expect(nodeById(singleProfile, 'mods').action).toBeNull()
  })

  it('подписи готовых узлов берутся из кадра, остальные состояния из решения о состоянии', () => {
    const ready = buildReadiness(readinessInput(allStates('ready')))
    expect(ready.nodes.map((node) => node.label)).toEqual([
      'Сервер онлайн',
      'Java готова',
      'Файлы на месте',
      'Моды проверены',
    ])

    const mixed = buildReadiness(
      readinessInput({ server: 'error', java: 'checking', files: 'not_needed', mods: 'ready' }),
    )
    expect(nodeById(mixed, 'server').label).toBe('Не удалось проверить')
    expect(nodeById(mixed, 'java').label).toBe('Проверка')
    expect(nodeById(mixed, 'files').label).toBe('Не нужен')
  })
})

describe('playersLabel: примеры TC-16', () => {
  it('склоняет число игроков по правилам русского языка', () => {
    expect(playersLabel(0)).toBe('0 игроков')
    expect(playersLabel(1)).toBe('1 игрок')
    expect(playersLabel(2)).toBe('2 игрока')
    expect(playersLabel(5)).toBe('5 игроков')
    expect(playersLabel(11)).toBe('11 игроков')
    expect(playersLabel(21)).toBe('21 игрок')
    expect(playersLabel(38)).toBe('38 игроков')
  })

  it('пустой статус не даёт подписи, отрицательное число показывается как ноль', () => {
    expect(playersLabel(null)).toBe('')
    expect(playersLabel(-3)).toBe('0 игроков')
  })
})

describe('INV-240-1: порядок узлов', () => {
  it('INV-240-1 держит четыре узла по порядку', () => {
    assert(property(INPUT, (input) => expectRingClosed(buildReadiness(input))), { numRuns: 100 })
  })

  it('INV-240-1 краснеет при перестановке узлов', () => {
    const run = check(
      property(INPUT, (input) => expectRingClosed(swapFirstNodes(buildReadiness(input)))),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-240-3: причина по состоянию узла', () => {
  it('INV-240-3 оставляет причину неготовым и ошибочным узлам и чистит готовым и ненужным', () => {
    assert(property(INPUT, (input) => expectNodeReasons(buildReadiness(input))), { numRuns: 100 })
  })

  it('INV-240-3 краснеет на пустой причине неготового узла', () => {
    const run = check(
      property(INPUT, (input) => expectNodeReasons(emptyFirstReason(buildReadiness(input)))),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-240-4: неготовый узел не горит', () => {
  it('INV-240-4 не даёт узлам error и not_ready признак isLit и тон успеха', () => {
    assert(property(INPUT, (input) => expectUnreadyNodesDark(buildReadiness(input))), { numRuns: 100 })
  })

  it('INV-240-4 краснеет на узле error, нарисованном готовым', () => {
    const run = check(
      property(INPUT, (input) => expectUnreadyNodesDark(lightFirstError(buildReadiness(input)))),
      { numRuns: 100 },
    )

    expect(run.failed).toBe(true)
  })
})

describe('INV-240-5: склонение числа игроков', () => {
  it('INV-240-5 склоняет остатки по правилам и пустой статус оставляет пустым', () => {
    assert(property(PLAYERS, (count) => expectPlayersLabel(count)), { numRuns: 200 })
  })

  it('INV-240-5 краснеет на постоянной форме игроков', () => {
    const run = check(
      property(constantFrom(1, 2, 21), (count) => expectPlayersLabelOf(() => 'игроков', count)),
      { numRuns: 10 },
    )

    expect(run.failed).toBe(true)
  })
})
