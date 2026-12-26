import { describe, expect, it } from 'vitest'
import { applyNumberStep } from '../numberStep'

describe('applyNumberStep', () => {
  it('increments and decrements by the step', () => {
    expect(applyNumberStep({ current: 5, delta: 1, step: 1 })).toBe(6)
    expect(applyNumberStep({ current: 5, delta: -1, step: 1 })).toBe(4)
  })

  it('keeps the fraction of the current value for an integer step', () => {
    expect(applyNumberStep({ current: 12.5, delta: 1, step: 1 })).toBe(13.5)
  })

  it('rounds fractional steps without float noise', () => {
    expect(applyNumberStep({ current: 0.2, delta: 1, step: 0.1 })).toBe(0.3)
    expect(applyNumberStep({ current: 0.3, delta: -1, step: 0.1 })).toBe(0.2)
  })

  it('clamps the result to the bounds', () => {
    expect(applyNumberStep({ current: 8, delta: 1, step: 1, min: 0, max: 8 })).toBe(8)
    expect(applyNumberStep({ current: 0, delta: -1, step: 1, min: 0, max: 8 })).toBe(0)
    expect(applyNumberStep({ current: 7, delta: 1, step: 1, min: 0, max: 8 })).toBe(8)
  })

  it('falls back to a step of one for invalid steps', () => {
    expect(applyNumberStep({ current: 1, delta: 1, step: 0 })).toBe(2)
    expect(applyNumberStep({ current: 1, delta: 1, step: Number.NaN })).toBe(2)
  })

  it('uses zero for a non-finite current value', () => {
    expect(applyNumberStep({ current: Number.NaN, delta: 1, step: 1 })).toBe(1)
  })
})
