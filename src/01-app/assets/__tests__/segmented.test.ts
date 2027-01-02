import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import * as sass from 'sass'
import { describe, expect, it } from 'vitest'

const assetsDir = join(process.cwd(), 'src/01-app/assets')
const controlDir = join(process.cwd(), 'src/06-shared/components')
const colorsScss = readFileSync(join(assetsDir, 'colors.scss'), 'utf-8')

const pixelToken = (name: string): number => {
  const value = colorsScss.match(new RegExp(`${name}:\\s*(\\d+)px`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в colors.scss`)
  return Number(value)
}

const tokenValue = (name: string): string => {
  const value = colorsScss.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в colors.scss`)
  return value.trim()
}

interface CssRule {
  selector: string
  body: string
}

const parseRules = (css: string): CssRule[] => {
  const rules: CssRule[] = []
  const pattern = /([^{}]+)\{([^{}]*)\}/g
  let match = pattern.exec(css)
  while (match !== null) {
    const selector = (match[1] ?? '').trim()
    const body = match[2] ?? ''
    if (selector) rules.push({ selector, body })
    match = pattern.exec(css)
  }
  return rules
}

const property = (body: string, name: string): string | undefined => {
  const declaration = body
    .split(';')
    .map((part) => part.trim())
    .find((part) => part.startsWith(`${name}:`))
  return declaration?.slice(name.length + 1).trim()
}

const hasRing = (body: string, color: string): boolean =>
  ['border', 'box-shadow', 'outline'].some((name) => (property(body, name) ?? '').includes(color))

const compile = (include: string): string =>
  sass.compileString(`@use 'mixins' as m;\n.harness { ${include} }`, { loadPaths: [assetsDir] }).css

const compileControl = (): string => {
  const source = readFileSync(join(controlDir, 'SegmentedControl.vue'), 'utf-8')
  const scss = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
  const { css } = sass.compileString(scss.slice(scss.indexOf('>') + 1).replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] })
  return css
}

const compiledBase = (include: string): CssRule => {
  const css = compile(include)
  const base = parseRules(css).find((rule) => rule.selector === '.harness')
  if (!base) throw new Error(`Базовое правило для ${include} не найдено`)
  return base
}

const horizontalPadding = (body: string): string => {
  const shorthand = property(body, 'padding')
  if (shorthand) return shorthand
  return `${property(body, 'padding-left') ?? ''} ${property(body, 'padding-right') ?? ''}`
}

describe('segmented mixins', () => {
  it('builds the segment body as a 4px padded pill on surface-light with an elevation-inset ring', () => {
    const base = compiledBase('@include m.segmented;')

    expect(property(base.body, 'display')).toBe('flex')
    expect(property(base.body, 'gap')).toBe('var(--space-4)')
    expect(property(base.body, 'padding')).toBe('var(--space-4)')
    expect(property(base.body, 'border-radius')).toBe('var(--radius-pill)')
    expect(property(base.body, 'background')).toBe('var(--surface-light)')
    expect(hasRing(base.body, 'var(--elevation-inset)')).toBe(true)
  })

  it('gives the item the 32px control height so the padded body totals 40', () => {
    const body = compiledBase('@include m.segmented;')
    const base = compiledBase('@include m.segmented-item;')
    const height = property(base.body, 'min-height') ?? property(base.body, 'height')

    expect(height).toBe('var(--control-height-sm)')
    expect(property(body.body, 'padding')).toBe('var(--space-4)')
    expect(pixelToken('--control-height-sm') + 2 * pixelToken('--space-4')).toBe(40)
  })

  it('keeps the inactive item muted at medium 14 with a 72px minimum width', () => {
    const base = compiledBase('@include m.segmented-item;')

    expect(property(base.body, 'color')).toBe('var(--login-text-muted)')
    expect(property(base.body, 'font-size')).toBe('var(--text-button)')
    expect(property(base.body, 'font-weight')).toBe('var(--weight-medium)')
    expect(property(base.body, 'min-width')).toBe('72px')
  })

  it('renders the active segment pressed on surface-active with an elevation-inset ring', () => {
    const active = parseRules(compile('@include m.segmented-item;')).find((rule) =>
      rule.selector === '.harness--active',
    )
    if (!active) throw new Error('Правило активного сегмента не найдено')

    expect(property(active.body, 'background')).toBe('var(--surface-active)')
    expect(property(active.body, 'color')).toBe('var(--login-text-primary)')
    expect(hasRing(active.body, 'var(--elevation-inset)')).toBe(true)
  })

  it('reserves 8 plus 20 for the counter and swaps its surface with the active segment', () => {
    expect(compile('@include m.segmented-item;')).not.toContain('span:first-of-type')

    const rules = parseRules(compileControl())
    const counter = rules.find((rule) => rule.selector === '.segmented__count')
    const accent = rules.find((rule) => rule.selector === '.segmented__count--accent')
    const activeCounter = rules.find((rule) =>
      rule.selector === '.segmented__item--active .segmented__count:not(.segmented__count--accent)')
    if (!counter || !accent || !activeCounter) throw new Error('Правило счётчика не найдено')

    expect(property(counter.body, 'min-width')).toBe('var(--badge-size)')
    expect(horizontalPadding(counter.body)).toBe('0 var(--space-4)')
    expect(pixelToken('--badge-size') + 2 * pixelToken('--space-4')).toBe(28)
    expect(property(counter.body, 'background')).toBe('var(--surface-active)')
    expect(property(activeCounter.body, 'background')).toBe('var(--surface-light)')
    expect(property(accent.body, 'background')).toBe('var(--accent-active-bg)')
  })

  it('restyles hover for the enabled inactive segment only', () => {
    const rules = parseRules(compile('@include m.segmented-item;'))
    const hover = rules.find((rule) => rule.selector.startsWith('.harness:hover'))
    if (!hover) throw new Error('Правило наведения не найдено')

    expect(hover.selector).toBe('.harness:hover:not(:disabled, .harness--active)')
    expect(property(hover.body, 'color')).toBe('var(--login-text-primary)')
  })

  it('dims a disabled segment to half opacity with a not-allowed cursor', () => {
    const disabled = parseRules(compile('@include m.segmented-item;')).find((rule) => rule.selector === '.harness:disabled')
    if (!disabled) throw new Error('Правило недоступного сегмента не найдено')

    expect(property(disabled.body, 'opacity')).toBe('0.5')
    expect(property(disabled.body, 'cursor')).toBe('not-allowed')
  })

  it('shows the focus ring only on focus-visible of the item and never on the static track', () => {
    expect(compile('@include m.segmented;')).not.toContain('focus')

    const rules = parseRules(compile('@include m.segmented-item;'))
    const keyboard = rules.filter((rule) => rule.selector.includes(':focus-visible'))
    const mouse = rules.filter((rule) => /:focus(?!-visible)/.test(rule.selector))

    expect(keyboard.some((rule) => (property(rule.body, 'outline') ?? '').includes('var(--focus-ring)'))).toBe(true)
    expect(keyboard.some((rule) => property(rule.body, 'outline-offset') === 'var(--focus-ring-offset)')).toBe(true)
    expect(mouse.some((rule) => (property(rule.body, 'outline') ?? '').includes('var(--focus-ring)'))).toBe(false)
  })

  it('keeps the active segment surface-active with its elevation-inset ring while it holds focus', () => {
    const rules = parseRules(compile('@include m.segmented-item;'))
    const active = rules.find((rule) => rule.selector === '.harness--active')
    const focused = rules.filter((rule) => rule.selector.includes(':focus-visible'))
    if (!active) throw new Error('Правило активного сегмента не найдено')

    expect(property(active.body, 'background')).toBe('var(--surface-active)')
    expect(hasRing(active.body, 'var(--elevation-inset)')).toBe(true)

    const hovered = rules.filter((rule) => rule.selector.startsWith('.harness:hover'))
    expect(hovered).toHaveLength(1)
    expect(hovered[0]?.selector).toBe('.harness:hover:not(:disabled, .harness--active)')

    for (const rule of focused) {
      expect(property(rule.body, 'background')).toBeUndefined()
      expect(property(rule.body, 'box-shadow')).toBeUndefined()
    }
  })

  it('rings focus with the 2px accent ring offset by 2', () => {
    expect(tokenValue('--focus-ring')).toBe('2px solid var(--accent-text)')
    expect(tokenValue('--focus-ring-offset')).toBe('2px')
  })

  it('styles the switcher as a 32px pill with 12px sides, an 18px icon through 24 and a 20px counter', () => {
    const css = compile('@include m.switch-pill;')
    const base = compiledBase('@include m.switch-pill;')

    expect(property(base.body, 'height')).toBe('var(--control-height-sm)')
    expect(property(base.body, 'border-radius')).toBe('var(--radius-pill)')
    expect(horizontalPadding(base.body)).toContain('var(--space-12)')
    expect(css).toContain('var(--icon-size)')
    expect(css).toContain('var(--space-24)')
    expect(css).toContain('var(--icon-size-sm)')
    expect(css).toContain('var(--badge-size)')
  })

  it('paints rest, hover, active and disabled switcher states from tokens', () => {
    const css = compile('@include m.switch-pill;')
    const base = compiledBase('@include m.switch-pill;')

    expect(property(base.body, 'background')).toBe('var(--surface-light)')
    expect(hasRing(base.body, 'var(--elevation-inset)')).toBe(true)
    expect(css).toContain('var(--surface-hover)')
    expect(css).toContain('var(--surface-active)')
    expect(css).toContain('var(--accent-active-bg)')
    expect(css).toContain('var(--accent-text)')
    expect(css).toMatch(/opacity:\s*0\.5/)
  })
})
