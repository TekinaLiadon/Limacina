import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const ROOT = process.cwd()

const readSource = (relativePath: string): string => readFileSync(join(ROOT, relativePath), 'utf-8')

type Declarations = Map<string, string>

const parseDeclarations = (source: string): Declarations => {
  const declarations: Declarations = new Map()
  for (const match of source.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)) {
    const name = match[1] ?? ''
    const value = (match[2] ?? '').replace(/\s+/g, ' ').trim()
    declarations.set(`--${name}`, value)
  }
  return declarations
}

const globalTokens = (): Declarations => parseDeclarations(readSource('src/01-app/assets/colors.scss'))

const themeTokens = (fileName: string): Declarations => {
  const source = readSource(`src/01-app/assets/themes/${fileName}`)
  const block = source.match(/\[data-theme="[^"]+"\]\s*\{([\s\S]*)\}/)?.[1]
  if (block === undefined) throw new Error(`блок data-theme не найден: ${fileName}`)
  return parseDeclarations(block)
}

const expectTokens = (declarations: Declarations, expected: Record<string, string>): void => {
  for (const [name, value] of Object.entries(expected)) {
    expect(declarations.get(name), name).toBe(value)
  }
}

const SHEET_SIZES: Record<string, string> = {
  '--radius-card': '8px',
  '--radius-card-lg': '12px',
  '--radius-modal': '12px',
  '--card-padding': 'var(--space-20)',
  '--page-padding-x': '28px',
  '--page-padding-y': '28px',
  '--sidebar-width': '240px',
  '--nav-row-height': '44px',
  '--nav-row-height-nested': '38px',
  '--nav-cap-size': '32px',
  '--titlebar-height': '44px',
  '--step-indicator-size': '20px',
  '--avatar-size-sm': '32px',
}

const SHEET_TYPOGRAPHY: Record<string, string> = {
  '--text-display': '36px',
  '--leading-display': '44px',
  '--tracking-display': '-0.02em',
  '--text-title': '20px',
  '--leading-title': '28px',
  '--tracking-title': '-0.01em',
  '--text-heading-xs': '16px',
  '--leading-heading-xs': '24px',
  '--tracking-heading-xs': '-0.01em',
  '--text-button': '14px',
  '--leading-button': '20px',
  '--text-button-lg': '16px',
  '--leading-button-lg': '24px',
  '--text-mono': '12px',
  '--leading-mono': '16px',
  '--tracking-caption': '0',
  '--weight-semibold': '600',
  '--weight-bold': '700',
}

const MOTION_TOKENS: Record<string, string> = {
  '--duration-fast': '150ms',
  '--duration-base': '250ms',
  '--duration-slow': '400ms',
  '--stagger-step': '25ms',
  '--ease-out': 'cubic-bezier(0.22, 1, 0.36, 1)',
}

const GLOBAL_ELEVATIONS: Record<string, string> = {
  '--elevation-highlight': 'inset 0 1px 0 rgb(255 255 255 / 8%)',
  '--elevation-small': '0 2px 4px rgb(0 0 0 / 50%)',
  '--elevation-raised': '0 8px 22px -4px rgb(0 0 0 / 70%)',
}

const PADDING_PRESETS: Record<string, string> = {
  '--pad-item': 'var(--space-4) var(--space-12)',
  '--pad-control': 'var(--space-8) var(--space-12)',
  '--pad-card': 'var(--space-16)',
  '--pad-panel': 'var(--space-20)',
  '--pad-popup': 'var(--space-24)',
}

const COMPONENT_SIZES: Record<string, string> = {
  '--control-height-xs': '28px',
  '--project-card-width': '216px',
  '--project-card-height': '56px',
  '--window-button-width': '46px',
}

const RING_TOKENS: Record<string, string> = {
  '--ring-accent': 'inset 0 0 0 var(--space-2) var(--login-accent)',
  '--ring-error': 'inset 0 0 0 var(--space-2) var(--error-border)',
  '--ring-surface': '0 0 0 var(--space-2) var(--surface-card)',
}

const LEGACY_RADII: Record<string, { card: string; modal: string }> = {
  'night-dark.scss': { card: '16px', modal: '16px' },
  'night-light.scss': { card: '16px', modal: '16px' },
  'lime-dark.scss': { card: '8px', modal: '12px' },
  'lime-light.scss': { card: '8px', modal: '12px' },
  'spark-dark.scss': { card: '16px', modal: '24px' },
  'spark-light.scss': { card: '16px', modal: '24px' },
  'monologue-dark.scss': { card: '18px', modal: '24px' },
  'monologue-light.scss': { card: '18px', modal: '24px' },
}

describe('размеры, отступы и корешок листа 01', () => {
  it('объявляет значения листа 01 в colors.scss', () => {
    expectTokens(globalTokens(), SHEET_SIZES)
  })

  it('не оставляет прежних значений в colors.scss', () => {
    const tokens = globalTokens()
    expect(tokens.get('--radius-card')).not.toBe('16px')
    expect(tokens.get('--radius-modal')).not.toBe('16px')
    expect(tokens.get('--card-padding')).not.toBe('var(--space-24)')
    expect(tokens.get('--page-padding-x')).not.toBe('var(--space-32)')
    expect(tokens.get('--page-padding-y')).not.toBe('var(--space-40)')
    expect(tokens.get('--sidebar-width')).not.toBe('220px')
    expect(tokens.get('--step-indicator-size')).not.toBe('24px')
    expect(tokens.get('--avatar-size-sm')).not.toBe('28px')
  })

  it('не вводит --space-28', () => {
    expect(globalTokens().has('--space-28')).toBe(false)
  })
})

describe('легаси-семейства', () => {
  it('сохраняют прежние радиусы', () => {
    for (const [fileName, expected] of Object.entries(LEGACY_RADII)) {
      const tokens = themeTokens(fileName)
      expect(tokens.get('--radius-card'), `${fileName} --radius-card`).toBe(expected.card)
      expect(tokens.get('--radius-modal'), `${fileName} --radius-modal`).toBe(expected.modal)
    }
  })
})

describe('типографика листа 01', () => {
  it('объявляет имена и числа из A15 и A16', () => {
    expectTokens(globalTokens(), SHEET_TYPOGRAPHY)
  })

  it('сохраняет прежние --text-heading и --text-heading-sm', () => {
    const tokens = globalTokens()
    expect(tokens.has('--text-heading')).toBe(true)
    expect(tokens.has('--text-heading-sm')).toBe(true)
  })
})

describe('движение', () => {
  it('держит длительности, stagger и кривую листа 01', () => {
    expectTokens(globalTokens(), MOTION_TOKENS)
  })
})

describe('тени', () => {
  it('объявляет три новых уровня в colors.scss значениями тёмного режима', () => {
    expectTokens(globalTokens(), GLOBAL_ELEVATIONS)
  })
})

describe('пресеты, размеры и кольца', () => {
  it('объявляет пресеты padding из шкалы space', () => {
    expectTokens(globalTokens(), PADDING_PRESETS)
  })

  it('объявляет размеры компонентов', () => {
    expectTokens(globalTokens(), COMPONENT_SIZES)
  })

  it('объявляет кольца акцента, ошибки и поверхности', () => {
    expectTokens(globalTokens(), RING_TOKENS)
  })

  it('не дублирует имена токенов в colors.scss', () => {
    const names = [...readSource('src/01-app/assets/colors.scss').matchAll(/--([a-z0-9-]+):/g)].map((match) => match[1] ?? '')

    expect(names.length).toBeGreaterThan(0)
    expect(new Set(names).size).toBe(names.length)
  })

  it('держит --elevation-inset во всех десяти темах', () => {
    const themes = [
      'default-dark',
      'default-light',
      'night-dark',
      'night-light',
      'lime-dark',
      'lime-light',
      'spark-dark',
      'spark-light',
      'monologue-dark',
      'monologue-light',
    ]

    for (const theme of themes) {
      expect(themeTokens(`${theme}.scss`).has('--elevation-inset'), theme).toBe(true)
    }
  })
})

const MODE_INDEPENDENT_TOKENS: string[] = [
  ...Object.keys(SHEET_SIZES).filter((name) => name !== '--radius-card' && name !== '--radius-modal'),
  ...Object.keys(SHEET_TYPOGRAPHY),
  ...Object.keys(MOTION_TOKENS),
  ...Object.keys(PADDING_PRESETS),
  ...Object.keys(COMPONENT_SIZES),
  ...Object.keys(RING_TOKENS),
]

describe('размеры от режима не зависят', () => {
  it('оба режима базовой темы дают значения глобального файла', () => {
    const global = globalTokens()
    const dark = themeTokens('default-dark.scss')
    const light = themeTokens('default-light.scss')
    for (const name of MODE_INDEPENDENT_TOKENS) {
      expect(global.get(name), `${name} в colors.scss`).toBeDefined()
      expect(dark.get(name) ?? global.get(name), `${name} в тёмном режиме`).toBe(global.get(name))
      expect(light.get(name) ?? global.get(name), `${name} в светлом режиме`).toBe(global.get(name))
    }
  })
})

const FONT_FAMILIES: { slug: string }[] = [{ slug: 'onest' }, { slug: 'inter' }]

const fontFaces = (source: string): { weight: string; urls: string[] }[] =>
  [...source.matchAll(/@font-face\s*\{([\s\S]*?)\}/g)].map((match) => {
    const body = match[1] ?? ''
    return {
      weight: body.match(/font-weight:\s*([^;]+);/)?.[1]?.trim() ?? '',
      urls: [...body.matchAll(/url\("([^"]+)"\)/g)].map((url) => url[1] ?? ''),
    }
  })

const sourcesBlock = (): string =>
  readSource('scripts/subset-fonts.ts').match(/export const SOURCES: FontSource\[\] = \[([\s\S]*?)\n\]/)?.[1] ??
  ''

const sourceWeights = (family: string): number[] => {
  const entry = sourcesBlock().match(new RegExp(`family: '${family}',[\\s\\S]*?weights: \\[([^\\]]*)\\]`))
  if (!entry) throw new Error(`SOURCES не содержит семейство ${family}`)
  return (entry[1] ?? '')
    .split(',')
    .map((part) => Number(part.trim()))
    .filter((weight) => !Number.isNaN(weight))
}

describe('шрифтовой конвейер', () => {
  it.each(['Inter', 'Onest'])('SOURCES объявляет веса 400, 500, 600 и 700 у %s', (family) => {
    expect(sourceWeights(family).sort((left, right) => left - right)).toEqual([400, 500, 600, 700])
  })

  for (const { slug } of FONT_FAMILIES) {
    it(`${slug}: у каждого @font-face один url, веса 600 и 700 на месте`, () => {
      const faces = fontFaces(readSource(`src/01-app/assets/fonts/${slug}/fonts.scss`))
      expect(faces.length).toBeGreaterThan(0)
      for (const face of faces) {
        expect(face.urls, `${slug} ${face.weight}: один url на @font-face`).toHaveLength(1)
      }
      const weights = new Set(faces.map((face) => face.weight))
      for (const weight of ['400', '500', '600', '700']) {
        expect(weights.has(weight), `${slug}: вес ${weight}`).toBe(true)
      }
      for (const weight of ['600', '700']) {
        const urls = faces.filter((face) => face.weight === weight).flatMap((face) => face.urls)
        expect(urls, `${slug}: подмножества веса ${weight}`).toHaveLength(4)
        for (const url of urls) {
          expect(existsSync(join(ROOT, `src/01-app/assets/fonts/${slug}/${url}`)), url).toBe(true)
        }
      }
    })
  }
})
