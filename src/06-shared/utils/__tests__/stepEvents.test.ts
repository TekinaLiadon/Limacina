import { describe, expect, it } from 'vitest'
import {
  array,
  assert,
  boolean,
  constantFrom,
  integer,
  property,
  record,
  string,
  uniqueArray,
} from 'fast-check'
import { applyStepEvent, computeStepProgress, createStepItem, type StepProgressItem } from '../stepEvents'
import { STEP_IDS, stepPlanItems, type StepId } from '../stepIds'
import type { StepEvent } from '../../types'

const pendingStep = (key: string): StepProgressItem => ({
  ...createStepItem(key, `label-${key}`, 0),
  status: 'pending',
})

const doneStep = (key: string): StepProgressItem => ({ ...pendingStep(key), status: 'done' })

const errorStep = (key: string): StepProgressItem => ({ ...pendingStep(key), status: 'error' })

const activeStep = (key: string, current: number, total: number): StepProgressItem => ({
  ...pendingStep(key),
  status: 'active',
  current,
  total,
})

const stepById = (steps: StepProgressItem[], key: string): StepProgressItem => {
  const step = steps.find((item) => item.key === key)
  if (step === undefined) throw new Error(`missing step ${key}`)
  return step
}

const emit = (steps: StepProgressItem[], event: StepEvent): void => applyStepEvent(steps, event)

type EventSpecKind = 'started' | 'progress' | 'detail' | 'finished' | 'failed'

interface EventSpec {
  kind: EventSpecKind
  keyOffset: number
  current: number
  total: number
  text: string
  skipped: boolean
}

const STEP_KEY = uniqueArray(constantFrom<StepId>(...Object.values(STEP_IDS)), {
  maxLength: 8,
})
const EVENT_SPECS = array(
  record({
    kind: constantFrom<EventSpecKind>('started', 'progress', 'detail', 'finished', 'failed'),
    keyOffset: integer({ min: -1, max: 7 }),
    current: integer({ min: 0, max: 100 }),
    total: integer({ min: 0, max: 100 }),
    text: string({ maxLength: 8 }),
    skipped: boolean(),
  }),
  { maxLength: 30 },
)

const eventKey = (keys: readonly StepId[], offset: number): string => {
  if (offset >= 0 && offset < keys.length) {
    const key = keys[offset]
    if (key !== undefined) return key
  }
  return `unknown-${Math.abs(offset)}`
}

const buildEvent = (spec: EventSpec, keys: readonly StepId[]): StepEvent => {
  const id = eventKey(keys, spec.keyOffset)
  if (spec.kind === 'started') return { type: 'started', id, label: spec.text }
  if (spec.kind === 'progress') {
    return { type: 'progress', id, current: spec.current, total: spec.total }
  }
  if (spec.kind === 'detail') return { type: 'detail', id, text: spec.text }
  if (spec.kind === 'finished') return { type: 'finished', id, skipped: spec.skipped }
  return { type: 'failed', id, message: spec.text }
}

const pendingPlan = (keys: readonly StepId[]): StepProgressItem[] =>
  stepPlanItems(keys).map((item) => ({
    ...createStepItem(item.key, item.label, 0),
    status: 'pending' as const,
  }))

describe('createStepItem', () => {
  it('creates an active step with zeroed progress', () => {
    expect(createStepItem('mc.jar', 'Клиент игры', 123)).toEqual({
      key: 'mc.jar',
      label: 'Клиент игры',
      status: 'active',
      skipped: false,
      untracked: false,
      current: 0,
      total: 0,
      detail: '',
      error: '',
      shownAt: 123,
    })
  })
})

describe('applyStepEvent', () => {
  it('started closes a previous active step left open by a lost finish', () => {
    const steps = [pendingStep('a'), pendingStep('b')]
    emit(steps, { type: 'started', id: 'a', label: 'A' })
    emit(steps, { type: 'started', id: 'b', label: 'B' })
    expect(stepById(steps, 'a')).toMatchObject({ status: 'done', skipped: true })
    expect(stepById(steps, 'b').status).toBe('active')
    expect(steps).toHaveLength(2)
  })

  it('started marks earlier pending steps as done and skipped', () => {
    const steps = [pendingStep('a'), pendingStep('b'), pendingStep('c')]
    emit(steps, { type: 'started', id: 'c', label: 'C' })
    expect(stepById(steps, 'a')).toMatchObject({ status: 'done', skipped: true })
    expect(stepById(steps, 'b')).toMatchObject({ status: 'done', skipped: true })
    expect(stepById(steps, 'c').status).toBe('active')
  })

  it('started appends an unknown step marked as untracked instead of failing', () => {
    const steps = [pendingStep('a')]
    emit(steps, { type: 'started', id: 'unexpected', label: 'Unexpected' })
    expect(steps).toHaveLength(2)
    expect(stepById(steps, 'unexpected')).toMatchObject({ status: 'active', untracked: true })
  })

  it('started appends an unknown step without resolving the earlier pending steps', () => {
    const steps = [pendingStep('a'), pendingStep('b')]
    emit(steps, { type: 'started', id: 'unexpected', label: 'Unexpected' })
    expect(stepById(steps, 'a').status).toBe('pending')
    expect(stepById(steps, 'b').status).toBe('pending')
    expect(stepById(steps, 'unexpected')).toMatchObject({ status: 'active', untracked: true })

    emit(steps, { type: 'finished', id: 'unexpected', skipped: false })
    expect(computeStepProgress(steps)).toBe(0)
  })

  it('started for a known step after an unknown one still closes the earlier steps', () => {
    const steps = [pendingStep('a'), pendingStep('b')]
    emit(steps, { type: 'started', id: 'unexpected', label: 'Unexpected' })
    emit(steps, { type: 'started', id: 'b', label: 'B' })
    expect(stepById(steps, 'a')).toMatchObject({ status: 'done', skipped: true })
    expect(stepById(steps, 'b').status).toBe('active')
    expect(stepById(steps, 'unexpected')).toMatchObject({ status: 'active', untracked: true })
  })

	  it('started re-activates an existing step with a fresh label', () => {
	    const steps = [doneStep('a')]
	    emit(steps, { type: 'started', id: 'a', label: 'Retry label' })
	    expect(stepById(steps, 'a')).toMatchObject({ status: 'active', label: 'Retry label' })
	  })

	  it('TC-5 started resets the stale counters, detail, error and skipped of an existing step', () => {
	    const steps: StepProgressItem[] = [
	      {
	        ...createStepItem('a', 'Старый шаг', 10),
	        status: 'done',
	        skipped: true,
	        current: 5,
	        total: 9,
	        detail: 'старый файл',
	        error: 'старая ошибка',
	      },
	    ]
	    emit(steps, { type: 'started', id: 'a', label: 'Retry label' })

	    const step = stepById(steps, 'a')
	    expect(step.status).toBe('active')
	    expect(step.label).toBe('Retry label')
	    expect(step.skipped).toBe(false)
	    expect(step.current).toBe(0)
	    expect(step.total).toBe(0)
	    expect(step.detail).toBe('')
	    expect(step.error).toBe('')
	    expect(step.shownAt).toBeGreaterThan(0)
	  })

  it('an unknown appended step does not distort the progress denominator', () => {
    const steps = [pendingStep('a'), pendingStep('b')]
    emit(steps, { type: 'started', id: 'a', label: 'A' })
    emit(steps, { type: 'finished', id: 'a', skipped: false })
    emit(steps, { type: 'started', id: 'b', label: 'B' })
    emit(steps, { type: 'progress', id: 'b', current: 5, total: 10 })
    expect(computeStepProgress(steps)).toBeCloseTo(75, 5)

    emit(steps, { type: 'started', id: 'unexpected', label: 'Unexpected' })

    expect(computeStepProgress(steps)).toBeCloseTo(75, 5)

    emit(steps, { type: 'finished', id: 'b', skipped: false })
    expect(computeStepProgress(steps)).toBe(100)
  })

  it('progress updates counters and ignores unknown ids', () => {
    const steps = [pendingStep('a')]
    emit(steps, { type: 'progress', id: 'missing', current: 1, total: 2 })
    emit(steps, { type: 'progress', id: 'a', current: 3, total: 10 })
    expect(stepById(steps, 'a')).toMatchObject({ current: 3, total: 10 })
    expect(steps).toHaveLength(1)
  })

  it('detail sets the text of the matching step', () => {
    const steps = [pendingStep('a')]
    emit(steps, { type: 'detail', id: 'a', text: 'file.jar' })
    expect(stepById(steps, 'a').detail).toBe('file.jar')
  })

  it('finished marks the step done with the skipped flag and clears detail', () => {
    const steps = [pendingStep('a')]
    emit(steps, { type: 'detail', id: 'a', text: 'leftover' })
    emit(steps, { type: 'finished', id: 'a', skipped: true })
    expect(stepById(steps, 'a')).toMatchObject({ status: 'done', skipped: true, detail: '' })
  })

  it('failed marks the step error with the message and clears detail', () => {
    const steps = [pendingStep('a')]
    emit(steps, { type: 'detail', id: 'a', text: 'leftover' })
    emit(steps, { type: 'failed', id: 'a', message: 'boom' })
    expect(stepById(steps, 'a')).toMatchObject({ status: 'error', error: 'boom', detail: '' })
  })
})

describe('stepEvents: свойства плана шагов', () => {
  it('произвольные события не теряют, не дублируют и не переставляют шаги плана', () => {
    assert(
      property(STEP_KEY, EVENT_SPECS, (keys, specs) => {
        const steps = pendingPlan(keys)
        const initialKeys = steps.map((step) => step.key)
        for (const spec of specs) {
          applyStepEvent(steps, buildEvent(spec, keys))
          const trackedKeys = steps.filter((step) => !step.untracked).map((step) => step.key)
          expect(trackedKeys).toEqual(initialKeys)
          expect(steps.slice(0, initialKeys.length).map((step) => step.key)).toEqual(initialKeys)
          expect(new Set(steps.map((step) => step.key)).size).toBe(steps.length)
          const progress = computeStepProgress(steps)
          expect(progress).toBeGreaterThanOrEqual(0)
          expect(progress).toBeLessThanOrEqual(100)
        }
      }),
      { numRuns: 100 },
    )
  })

  it('последовательный проход по плану завершает все шаги без потерь и дублей', () => {
    assert(
      property(STEP_KEY, (keys) => {
        const steps = pendingPlan(keys)
        keys.forEach((key, index) => {
          applyStepEvent(steps, { type: 'started', id: key, label: `Шаг ${index + 1}` })
          applyStepEvent(steps, {
            type: 'progress',
            id: key,
            current: index + 1,
            total: keys.length,
          })
          applyStepEvent(steps, { type: 'detail', id: key, text: 'файл' })
          applyStepEvent(steps, { type: 'finished', id: key, skipped: false })
        })
        expect(steps.map((step) => step.key)).toEqual(keys)
        expect(steps).toHaveLength(keys.length)
        expect(steps.every((step) => step.status === 'done')).toBe(true)
        expect(computeStepProgress(steps)).toBe(keys.length === 0 ? 0 : 100)
      }),
      { numRuns: 100 },
    )
  })
})

describe('computeStepProgress', () => {
  it('returns 0 for an empty plan', () => {
    expect(computeStepProgress([])).toBe(0)
  })

  it('returns 0 while every step is pending', () => {
    expect(computeStepProgress([pendingStep('a'), pendingStep('b')])).toBe(0)
  })

  it('returns 100 when every step is finished', () => {
    expect(computeStepProgress([doneStep('a'), doneStep('b')])).toBe(100)
  })

  it('counts error steps as completed', () => {
    expect(computeStepProgress([errorStep('a'), doneStep('b')])).toBe(100)
  })

  it('adds the active step fraction to the completed share', () => {
    expect(computeStepProgress([doneStep('a'), activeStep('b', 5, 10)])).toBeCloseTo(75, 5)
  })

  it('counts an active step without totals as plain pending', () => {
    expect(computeStepProgress([doneStep('a'), activeStep('b', 0, 0)])).toBeCloseTo(50, 5)
  })

  it('clamps the active fraction at 1', () => {
    expect(computeStepProgress([doneStep('a'), activeStep('b', 5, 4)])).toBeCloseTo(100, 5)
  })

  it('adds the fractions of parallel active steps', () => {
    expect(computeStepProgress([activeStep('a', 1, 2), activeStep('b', 1, 4)])).toBeCloseTo(37.5, 5)
  })

  it('caps the summed parallel fractions at full progress', () => {
    expect(computeStepProgress([activeStep('a', 10, 10), activeStep('b', 9, 9)])).toBe(100)
  })

  it('mixes done steps with parallel active fractions', () => {
    expect(
      computeStepProgress([doneStep('a'), activeStep('b', 1, 4), activeStep('c', 1, 2)]),
    ).toBeCloseTo(58.3333, 3)
  })
})
