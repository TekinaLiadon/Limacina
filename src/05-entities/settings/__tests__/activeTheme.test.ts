import { describe, expect, it } from 'vitest'
import { assert, check, constantFrom, oneof, property, string } from 'fast-check'
import { normalizeTheme, parseThemeId, resolveActiveTheme, THEME_FAMILIES } from '../themes'

const KNOWN_THEMES: string[] = THEME_FAMILIES.flatMap((family) => [
  `${family.id}-dark`,
  `${family.id}-light`,
])

const savedTheme = oneof(
  constantFrom('', 'nope', 'default', 'lime', 'monologue-light', ...KNOWN_THEMES),
  string(),
)

const EXAMPLES: [string][] = ['', 'nope', 'default-dark', 'default-light', 'lime-dark', 'monologue-light'].map((theme) => [theme])

describe('resolveActiveTheme', () => {
  it('сводит сохранённое семейство к базовому в сохранённом режиме', () => {
    expect(resolveActiveTheme('lime-dark')).toBe('default-dark')
    expect(resolveActiveTheme('monologue-light')).toBe('default-light')
    expect(resolveActiveTheme('default-dark')).toBe('default-dark')
    expect(resolveActiveTheme('default-light')).toBe('default-light')
  })

  it('берёт тёмный режим для пустой строки и неизвестного семейства', () => {
    expect(resolveActiveTheme('')).toBe('default-dark')
    expect(resolveActiveTheme('nope')).toBe('default-dark')
    expect(resolveActiveTheme('nope-light')).toBe('default-dark')
  })

  it('не перезаписывает сохранённый выбор в localStorage', () => {
    localStorage.setItem('limacina-theme', 'lime-dark')

    resolveActiveTheme('lime-dark')

    expect(localStorage.getItem('limacina-theme')).toBe('lime-dark')
    localStorage.clear()
  })
})

describe('resolveActiveTheme инварианты', () => {
  it('INV-1: семейство активной темы всегда default', () => {
    assert(
      property(savedTheme, (saved) => {
        expect(parseThemeId(resolveActiveTheme(saved)).family).toBe('default')
      }),
      { numRuns: 100, examples: EXAMPLES },
    )
  })

  it('INV-1 краснеет на подсаженном нарушении', () => {
    const violating = (saved: string): string => saved

    const run = check(
      property(savedTheme, (saved) => {
        expect(parseThemeId(violating(saved)).family).toBe('default')
      }),
      { numRuns: 100, examples: [['lime-dark']] },
    )

    expect(run.failed).toBe(true)
  })

  it('INV-2: режим активной темы равен режиму нормализованного сохранённого значения', () => {
    assert(
      property(savedTheme, (saved) => {
        expect(parseThemeId(resolveActiveTheme(saved)).mode).toBe(parseThemeId(normalizeTheme(saved)).mode)
      }),
      { numRuns: 100, examples: EXAMPLES },
    )
  })

  it('INV-2 краснеет на подсаженном нарушении', () => {
    const violating = (saved: string): string =>
      parseThemeId(saved).mode === 'light' ? 'default-dark' : 'default-light'

    const run = check(
      property(savedTheme, (saved) => {
        expect(parseThemeId(violating(saved)).mode).toBe(parseThemeId(normalizeTheme(saved)).mode)
      }),
      { numRuns: 100, examples: [['default-light']] },
    )

    expect(run.failed).toBe(true)
  })

  it('INV-3: результат всегда известный идентификатор темы', () => {
    assert(
      property(savedTheme, (saved) => {
        const active = resolveActiveTheme(saved)
        expect(normalizeTheme(active)).toBe(active)
        expect(THEME_FAMILIES.some((family) => family.id === parseThemeId(active).family)).toBe(true)
      }),
      { numRuns: 100, examples: EXAMPLES },
    )
  })

  it('INV-3 краснеет на подсаженном нарушении', () => {
    const violating = (saved: string): string => `${saved}-x`

    const run = check(
      property(savedTheme, (saved) => {
        const active = violating(saved)
        expect(normalizeTheme(active)).toBe(active)
      }),
      { numRuns: 100, examples: [['lime-dark']] },
    )

    expect(run.failed).toBe(true)
  })

  it('INV-4: повторный вызов на результате даёт тот же результат', () => {
    assert(
      property(savedTheme, (saved) => {
        const active = resolveActiveTheme(saved)
        expect(resolveActiveTheme(active)).toBe(active)
      }),
      { numRuns: 100, examples: EXAMPLES },
    )
  })

  it('INV-4 краснеет на подсаженном нарушении', () => {
    const violating = (saved: string): string =>
      parseThemeId(saved).mode === 'dark' ? 'default-light' : 'default-dark'

    const run = check(
      property(savedTheme, (saved) => {
        const active = violating(saved)
        expect(violating(active)).toBe(active)
      }),
      { numRuns: 100, examples: [['default-dark']] },
    )

    expect(run.failed).toBe(true)
  })
})
