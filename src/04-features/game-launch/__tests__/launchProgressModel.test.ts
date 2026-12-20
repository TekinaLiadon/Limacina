import { describe, expect, it } from 'vitest'
import {
  assert,
  check,
  constantFrom,
  integer,
  property,
  record,
  type Arbitrary,
} from 'fast-check'
import { buildLaunchDial, buildStepsWindow, type LaunchDialState } from '@/04-features'
import type { StepProgressItem } from '@/06-shared'

type StepStatus = StepProgressItem['status']

interface Frame {
  progress: number
  steps: StepProgressItem[]
}

interface PlanShape {
  done: number
  middle: 'none' | 'error' | 'active'
  pending: number
  untrackedBefore: number
  untrackedAfter: number
}

const WINDOW_LIMIT = 7
const PROGRESS = integer({ min: -50, max: 150 })

const makeStep = (
  index: number,
  status: StepStatus,
  overrides: Partial<StepProgressItem> = {},
): StepProgressItem => ({
  key: `step-${index}`,
  label: `Шаг ${index}`,
  status,
  skipped: false,
  untracked: false,
  current: 0,
  total: 0,
  detail: '',
  error: '',
  shownAt: 0,
  ...overrides,
})

const makePlan = (length: number, activeIndex: number): StepProgressItem[] =>
  Array.from({ length }, (_, position) =>
    makeStep(
      position + 1,
      position < activeIndex ? 'done' : position === activeIndex ? 'active' : 'pending',
    ),
  )

const withActiveProgress = (
  steps: StepProgressItem[],
  current: number,
  total: number,
): StepProgressItem[] =>
  steps.map((step) => (step.status === 'active' ? { ...step, current, total } : step))

const tracked = (steps: StepProgressItem[]): StepProgressItem[] =>
  steps.filter((step) => !step.untracked)

const keys = (steps: StepProgressItem[]): string[] => steps.map((step) => step.key)

const anchorIndex = (steps: StepProgressItem[]): number => {
  const active = steps.findIndex((step) => step.status === 'active')
  if (active !== -1) return active
  const error = steps.findIndex((step) => step.status === 'error')
  if (error !== -1) return error
  for (let index = steps.length - 1; index >= 0; index -= 1) {
    if (steps[index]?.status !== 'pending') return index
  }
  return steps.length > 0 ? 0 : -1
}

const expectedWindow = (steps: StepProgressItem[]): StepProgressItem[] => {
  if (steps.length === 0) return []
  const anchor = anchorIndex(steps)
  return steps.slice(anchor, anchor + WINDOW_LIMIT)
}

const PLAN_SHAPE: Arbitrary<PlanShape> = record({
  done: integer({ min: 0, max: 20 }),
  middle: constantFrom('none', 'error', 'active'),
  pending: integer({ min: 0, max: 20 }),
  untrackedBefore: integer({ min: 0, max: 2 }),
  untrackedAfter: integer({ min: 0, max: 2 }),
})

const planFromShape = (shape: PlanShape): StepProgressItem[] => {
  const steps: StepProgressItem[] = []
  const push = (status: StepStatus, overrides: Partial<StepProgressItem> = {}): void => {
    steps.push(makeStep(steps.length + 1, status, overrides))
  }
  for (let index = 0; index < shape.untrackedBefore; index += 1) {
    push('active', { untracked: true, key: `head-${index + 1}` })
  }
  for (let index = 0; index < shape.done; index += 1) push('done')
  if (shape.middle === 'error') push('error')
  if (shape.middle === 'active') push('active')
  for (let index = 0; index < shape.pending; index += 1) push('pending')
  for (let index = 0; index < shape.untrackedAfter; index += 1) {
    push('done', { untracked: true, key: `tail-${index + 1}` })
  }
  return steps
}

const FRAME: Arbitrary<Frame> = record({ progress: PROGRESS, shape: PLAN_SHAPE }).map(
  ({ progress, shape }) => ({ progress, steps: planFromShape(shape) }),
)

describe('примеры кадра запуска', () => {
  it('TC-2: четыре пройденных шага и активный пятый на 60 процентах дают 46 процентов и подпись 4 из 10', () => {
    const state = buildLaunchDial(withActiveProgress(makePlan(10, 4), 60, 100), 46)

    expect(state.fraction).toBeCloseTo(0.46)
    expect(state.percent).toBe(46)
    expect(state.countLabel).toBe('4 из 10')
    expect(state.done).toBe(4)
    expect(state.total).toBe(10)
  })

  it('TC-3: заголовок, несокращённое название шага и журнал с подробностью без идентификатора шага', () => {
    const steps = makePlan(10, 4).map((step) =>
      step.status === 'active' ? { ...step, detail: 'Скачивание библиотек' } : step,
    )

    const state = buildLaunchDial(steps, 46)

    expect(state.title).toBe('Подготовка запуска')
    expect(state.currentLabel).toBe('Шаг 5')
    expect(state.currentId).toBe('step-5')
    expect(state.logLine).toBe('Скачивание библиотек')
  })

  it('TC-3: без подробности журнал пустой', () => {
    expect(buildLaunchDial(makePlan(10, 4), 46).logLine).toBe('')
  })

  it('TC-3: показывает счётчик прогресса активного шага, когда он сообщил общее количество', () => {
    const state = buildLaunchDial(withActiveProgress(makePlan(10, 4), 3, 10), 46)

    expect(state.currentProgress).toBe('3 из 10')
    expect(buildLaunchDial(makePlan(10, 4), 46).currentProgress).toBe('')
  })

  it('TC-19: прогресс ниже нуля ограничивается нулём', () => {
    const state = buildLaunchDial(makePlan(10, 4), -30)

    expect(state.fraction).toBe(0)
    expect(state.percent).toBe(0)
  })

  it('TC-19: прогресс выше ста ограничивается максимумом', () => {
    const state = buildLaunchDial(makePlan(10, 4), 130)

    expect(state.fraction).toBe(1)
    expect(state.percent).toBe(100)
    expect(state.done).toBeLessThanOrEqual(state.total)
  })

  it('TC-20: пустой список даёт нули, подпись 0 из 0 и пустое окно', () => {
    const state = buildLaunchDial([], 0)

    expect(state.fraction).toBe(0)
    expect(state.percent).toBe(0)
    expect(state.countLabel).toBe('0 из 0')
    expect(state.steps).toEqual([])
  })

  it('TC-21: окно начинается с активного шага', () => {
    expect(buildLaunchDial(makePlan(10, 0), 0).steps[0]?.key).toBe('step-1')
  })

  it('TC-21: без активного окно начинается с ошибочного шага', () => {
    const steps = [
      makeStep(1, 'done'),
      makeStep(2, 'error'),
      ...Array.from({ length: 8 }, (_, index) => makeStep(index + 3, 'pending')),
    ]

    expect(buildLaunchDial(steps, 0).steps[0]?.key).toBe('step-2')
  })

  it('TC-21: без активного и ошибочного окно начинается с последнего не pending', () => {
    const steps = [
      makeStep(1, 'done'),
      makeStep(2, 'done'),
      makeStep(3, 'done'),
      ...Array.from({ length: 7 }, (_, index) => makeStep(index + 4, 'pending')),
    ]

    expect(buildLaunchDial(steps, 0).steps[0]?.key).toBe('step-3')
  })

  it('TC-21: когда все шаги в pending, окно начинается с первого', () => {
    expect(buildLaunchDial(makePlan(10, -1), 0).steps[0]?.key).toBe('step-1')
  })

  it('TC-21: untracked шаги не входят ни в окно, ни в общее число', () => {
    const steps = [
      makeStep(1, 'active', { untracked: true, key: 'head-extra' }),
      ...makePlan(3, -1),
      makeStep(5, 'done', { untracked: true, key: 'tail-extra' }),
    ]

    const state = buildLaunchDial(steps, 0)

    expect(state.total).toBe(3)
    expect(keys(state.steps)).toEqual(['step-1', 'step-2', 'step-3'])
  })

  it('TC-22: онлайн проект без загрузчика даёт пять шагов, офлайн проект три', () => {
    expect(buildLaunchDial(makePlan(5, 2), 20).total).toBe(5)
    expect(buildLaunchDial(makePlan(3, 1), 20).total).toBe(3)
  })

  it('TC-23: план из десяти, активен первый: окно из семи строк от активного', () => {
    expect(keys(buildLaunchDial(makePlan(10, 0), 0).steps)).toEqual([
      'step-1',
      'step-2',
      'step-3',
      'step-4',
      'step-5',
      'step-6',
      'step-7',
    ])
  })

  it('TC-24: план из десяти, активен пятый: окно начинается с пятого и идёт до десятого, шесть строк', () => {
    expect(keys(buildLaunchDial(makePlan(10, 4), 0).steps)).toEqual([
      'step-5',
      'step-6',
      'step-7',
      'step-8',
      'step-9',
      'step-10',
    ])
  })

  it('TC-24: buildStepsWindow отдаёт окно от якоря не длиннее семи строк', () => {
    expect(keys(buildStepsWindow(makePlan(10, 4)))).toEqual([
      'step-5',
      'step-6',
      'step-7',
      'step-8',
      'step-9',
      'step-10',
    ])
    expect(buildStepsWindow(makePlan(20, 0))).toHaveLength(WINDOW_LIMIT)
  })

  it('TC-25: план из десяти, активен последний: окно начинается с активного и кончается последним шагом', () => {
    expect(keys(buildLaunchDial(makePlan(10, 9), 0).steps)).toEqual(['step-10'])
  })

  it('TC-26: план установки из двадцати, активен пятнадцатый: окно с пятнадцатого по двадцатый, шесть строк', () => {
    const expected = Array.from({ length: 6 }, (_, index) => `step-${15 + index}`)

    expect(keys(buildLaunchDial(makePlan(20, 14), 0).steps)).toEqual(expected)
  })
})

describe('INV-249-1: доля циферблата от 0 до 1', () => {
  const verify = (state: LaunchDialState): void => {
    expect(state.fraction).toBeGreaterThanOrEqual(0)
    expect(state.fraction).toBeLessThanOrEqual(1)
  }

  it('INV-249-1: доля лежит в отрезке от 0 до 1 при любом прогрессе и наборе шагов', () => {
    assert(
      property(FRAME, (frame) => verify(buildLaunchDial(frame.steps, frame.progress))),
      { numRuns: 100 },
    )
  })

  it('INV-249-1 краснеет, когда доля больше 1', () => {
    const planted = (state: LaunchDialState): LaunchDialState => ({ ...state, fraction: 2 })

    expect(
      check(property(FRAME, (frame) => verify(buildLaunchDial(frame.steps, frame.progress))), {
        numRuns: 100,
      }).failed,
    ).toBe(false)
    expect(
      check(
        property(FRAME, (frame) => verify(planted(buildLaunchDial(frame.steps, frame.progress)))),
        { numRuns: 100 },
      ).failed,
    ).toBe(true)
  })
})

describe('INV-249-2: процент в центре', () => {
  const steps = makePlan(10, 4)

  const verify = (state: LaunchDialState): void => {
    expect(state.percent).toBe(Math.min(100, Math.max(0, Math.round(state.fraction * 100))))
  }

  it('INV-249-2: процент равен округлению доли, умноженной на 100', () => {
    assert(property(PROGRESS, (progress) => verify(buildLaunchDial(steps, progress))), {
      numRuns: 100,
    })
  })

  it('INV-249-2 краснеет, когда процент округлён вниз вместо округления', () => {
    const planted = (state: LaunchDialState): LaunchDialState => ({
      ...state,
      percent: Math.floor(state.fraction * 100),
    })

    expect(
      check(property(PROGRESS, (progress) => verify(buildLaunchDial(steps, progress))), {
        numRuns: 100,
      }).failed,
    ).toBe(false)
    expect(
      check(
        property(PROGRESS, (progress) => verify(planted(buildLaunchDial(steps, progress)))),
        { numRuns: 100, examples: [[29]] },
      ).failed,
    ).toBe(true)
  })
})

describe('INV-249-3: пройденные, общее число и текущий шаг', () => {
  const verify = (state: LaunchDialState, steps: StepProgressItem[]): void => {
    const visible = tracked(steps)
    const active = visible.find((step) => step.status === 'active')

    expect(state.done).toBeLessThanOrEqual(state.total)
    expect(state.total).toBe(visible.length)
    expect(state.done).toBe(visible.filter((step) => step.status === 'done').length)
    expect(state.currentId).toBe(active?.key ?? '')
  }

  it('INV-249-3: пройденных не больше общего, currentId это ключ активного отслеживаемого шага', () => {
    assert(
      property(FRAME, (frame) =>
        verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
      ),
      { numRuns: 100 },
    )
  })

  it('INV-249-3 краснеет, когда пройденных больше общего', () => {
    const planted = (state: LaunchDialState): LaunchDialState => ({
      ...state,
      done: state.total + 1,
    })

    expect(
      check(
        property(FRAME, (frame) =>
          verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(false)
    expect(
      check(
        property(FRAME, (frame) =>
          verify(planted(buildLaunchDial(frame.steps, frame.progress)), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(true)
  })
})

describe('INV-249-4: окно колонки от якоря', () => {
  const verify = (state: LaunchDialState, steps: StepProgressItem[]): void => {
    expect(keys(state.steps)).toEqual(keys(expectedWindow(tracked(steps))))
  }

  it('INV-249-4: окно начинается с якоря и идёт вперёд до семи строк', () => {
    assert(
      property(FRAME, (frame) =>
        verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
      ),
      { numRuns: 100 },
    )
  })

  it('INV-249-4 краснеет, когда окно начинается не с якоря', () => {
    const planted = (state: LaunchDialState): LaunchDialState => ({
      ...state,
      steps: state.steps.slice(1),
    })

    expect(
      check(
        property(FRAME, (frame) =>
          verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(false)
    expect(
      check(
        property(FRAME, (frame) =>
          verify(planted(buildLaunchDial(frame.steps, frame.progress)), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(true)
  })
})

describe('INV-249-5: заголовок состояния', () => {
  const verify = (state: LaunchDialState, steps: StepProgressItem[]): void => {
    const visible = tracked(steps)
    const active = visible.find((step) => step.status === 'active')
    const last = visible[visible.length - 1]
    const lastIsActive = active !== undefined && last !== undefined && active.key === last.key

    expect(state.title).toBe(lastIsActive ? 'Запуск игры' : 'Подготовка запуска')
    expect(state.isLaunchingGame).toBe(lastIsActive)
  }

  it('INV-249-5: Запуск игры тогда и только тогда, когда активен последний отслеживаемый шаг', () => {
    assert(
      property(FRAME, (frame) =>
        verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
      ),
      { numRuns: 100 },
    )
  })

  it('INV-249-5: пример, активен последний шаг плана', () => {
    const launching = buildLaunchDial(makePlan(10, 9), 100)
    expect(launching.title).toBe('Запуск игры')
    expect(launching.isLaunchingGame).toBe(true)

    const preparing = buildLaunchDial(makePlan(10, 4), 46)
    expect(preparing.title).toBe('Подготовка запуска')
    expect(preparing.isLaunchingGame).toBe(false)
  })

  it('INV-249-5 краснеет, когда Запуск игры вернулся не для последнего шага', () => {
    const planted = (state: LaunchDialState): LaunchDialState => ({
      ...state,
      title: state.title === 'Запуск игры' ? 'Подготовка запуска' : 'Запуск игры',
    })

    expect(
      check(
        property(FRAME, (frame) =>
          verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(false)
    expect(
      check(
        property(FRAME, (frame) =>
          verify(planted(buildLaunchDial(frame.steps, frame.progress)), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(true)
  })
})

describe('INV-249-6: размер и содержимое окна', () => {
  const verify = (state: LaunchDialState, steps: StepProgressItem[]): void => {
    const visible = tracked(steps)
    const active = visible.find((step) => step.status === 'active')

    expect(state.steps.length).toBeLessThanOrEqual(WINDOW_LIMIT)
    if (active) expect(state.steps.some((step) => step.key === active.key)).toBe(true)
    if (visible.length > 0) expect(state.steps.length).toBeGreaterThan(0)
  }

  it('INV-249-6: окно не длиннее семи строк, содержит активный шаг и не пустое при непустом плане', () => {
    assert(
      property(FRAME, (frame) =>
        verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
      ),
      { numRuns: 100 },
    )
  })

  it('INV-249-6 краснеет, когда окно из восьми строк', () => {
    const planted = (state: LaunchDialState): LaunchDialState => {
      if (state.steps.length === 0) return state
      const rows = Array.from(
        { length: 8 },
        (_, index) => state.steps[index % state.steps.length] as StepProgressItem,
      )
      return { ...state, steps: rows }
    }

    expect(
      check(
        property(FRAME, (frame) =>
          verify(buildLaunchDial(frame.steps, frame.progress), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(false)
    expect(
      check(
        property(FRAME, (frame) =>
          verify(planted(buildLaunchDial(frame.steps, frame.progress)), frame.steps),
        ),
        { numRuns: 100 },
      ).failed,
    ).toBe(true)
  })
})
