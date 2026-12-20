import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { THEME_FAMILIES } from '@/05-entities'

type Rgba = { r: number; g: number; b: number; a: number }
type Declarations = Map<string, string>
type Mode = 'dark' | 'light'

const MODES: Mode[] = ['dark', 'light']
const THEMES_DIR = 'src/01-app/assets/themes'
const projectRoot = process.cwd()

const readSource = (relativePath: string): string => readFileSync(join(projectRoot, relativePath), 'utf8')

const parseBlock = (source: string, blockPattern: RegExp): Declarations => {
  const body = source.match(blockPattern)?.[1]
  if (body === undefined) throw new Error('блок объявлений не найден')
  const declarations: Declarations = new Map()
  for (const match of body.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)) {
    const [, name, value] = match
    if (name === undefined || value === undefined) continue
    declarations.set(`--${name}`, value.replace(/\s+/g, ' ').trim())
  }
  return declarations
}

const readTheme = (name: string): Declarations =>
  parseBlock(readSource(`${THEMES_DIR}/${name}.scss`), /\[data-theme="[^"]+"\]\s*\{([\s\S]*)\}/)

const readGlobalColors = (): Declarations => parseBlock(readSource('src/01-app/assets/colors.scss'), /:root\s*\{([\s\S]*?)\n\}/)

const baseTheme = (mode: Mode): Declarations => readTheme(`default-${mode}`)

const parseColor = (raw: string): Rgba => {
  const value = raw.trim()
  const digits = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.exec(value)?.[1]
  if (digits !== undefined) {
    const channel = (part: string): number => parseInt(part, 16)
    if (digits.length === 3) {
      const [r, g, b] = digits.split('')
      if (r !== undefined && g !== undefined && b !== undefined) {
        return { r: channel(r + r), g: channel(g + g), b: channel(b + b), a: 1 }
      }
    }
    return {
      r: channel(digits.slice(0, 2)),
      g: channel(digits.slice(2, 4)),
      b: channel(digits.slice(4, 6)),
      a: digits.length === 8 ? channel(digits.slice(6, 8)) / 255 : 1,
    }
  }
  const inner = /^rgba?\(([^)]+)\)$/i.exec(value)?.[1]
  if (inner === undefined) throw new Error(`не удалось разобрать цвет: ${raw}`)
  const parts = inner.split(/[,\s/]+/).filter(Boolean)
  const channel = (part: string | undefined): number => Number((part ?? '').replace('%', ''))
  const [, , , alphaPart] = parts
  const alpha = alphaPart === undefined ? 1 : alphaPart.endsWith('%') ? Number(alphaPart.slice(0, -1)) / 100 : Number(alphaPart)
  return { r: channel(parts[0]), g: channel(parts[1]), b: channel(parts[2]), a: Number.isNaN(alpha) ? 1 : alpha }
}

const composite = (top: Rgba, bottom: Rgba): Rgba => ({
  r: Math.round(top.r * top.a + bottom.r * (1 - top.a)),
  g: Math.round(top.g * top.a + bottom.g * (1 - top.a)),
  b: Math.round(top.b * top.a + bottom.b * (1 - top.a)),
  a: 1,
})

const luminance = ({ r, g, b }: Rgba): number => {
  const linear = (channel: number): number => {
    const normalized = channel / 255
    return normalized <= 0.03928 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

const contrast = (foreground: Rgba, background: Rgba): number => {
  const first = luminance(foreground)
  const second = luminance(background)
  return (Math.max(first, second) + 0.05) / (Math.min(first, second) + 0.05)
}

const normalizeShadow = (value: string): string =>
  value
    .replace(/#[0-9a-f]{3,8}\b|rgba?\([^)]*\)/gi, (token) => {
      const color = parseColor(token)
      return `rgba(${color.r}, ${color.g}, ${color.b}, ${color.a.toFixed(4)})`
    })
    .replace(/\s+/g, ' ')
    .trim()

const expectColor = (actual: string | undefined, expected: string): void => {
  expect(actual, `токен отсутствует, ожидался ${expected}`).toBeDefined()
  const left = parseColor(actual ?? '')
  const right = parseColor(expected)
  expect(left.r, `${actual} r`).toBe(right.r)
  expect(left.g, `${actual} g`).toBe(right.g)
  expect(left.b, `${actual} b`).toBe(right.b)
  expect(left.a, `${actual} alpha`).toBeCloseTo(right.a, 2)
}

const NEW_TOKEN_NAMES: string[] = [
  '--surface-card',
  '--border-strong',
  '--accent-icon-fill',
  '--success',
  '--success-bg',
  '--radius-card-lg',
  '--nav-row-height',
  '--nav-row-height-nested',
  '--nav-cap-size',
  '--titlebar-height',
  '--elevation-highlight',
  '--elevation-small',
  '--elevation-raised',
]

const NEW_COLORS: Record<string, Record<Mode, string>> = {
  '--surface-card': { dark: '#272431', light: '#ffffff' },
  '--border-strong': { dark: '#ffffff26', light: '#00000026' },
  '--accent-icon-fill': { dark: '#e8c46a73', light: '#8f641045' },
  '--success': { dark: '#6ccb8f', light: '#0d6b3f' },
  '--success-bg': { dark: '#6ccb8f24', light: '#0f7a481a' },
}

const NEW_NUMBERS: Record<string, string> = {
  '--radius-card-lg': '12px',
  '--nav-row-height': '44px',
  '--nav-row-height-nested': '38px',
  '--nav-cap-size': '32px',
  '--titlebar-height': '44px',
}

const ELEVATION_LEVELS: Record<string, Record<Mode, string>> = {
  '--elevation-inset': {
    dark: 'inset 0 0 0 1px rgb(255 255 255 / 8%)',
    light: 'inset 0 0 0 1px rgb(0 0 0 / 7%)',
  },
  '--elevation-inset-strong': {
    dark: 'inset 0 0 0 1px rgb(255 255 255 / 15%)',
    light: 'inset 0 0 0 1px rgb(0 0 0 / 15%)',
  },
  '--elevation-highlight': {
    dark: 'inset 0 1px 0 rgb(255 255 255 / 8%)',
    light: 'inset 0 1px 0 rgb(255 255 255 / 100%)',
  },
  '--elevation-small': {
    dark: '0 2px 4px rgb(0 0 0 / 50%)',
    light: '0 1px 3px rgb(0 0 0 / 19%)',
  },
  '--elevation-card': {
    dark: '0 4px 12px -2px rgb(0 0 0 / 60%)',
    light: '0 2px 5px rgb(0 0 0 / 15%), 0 1px 2px rgb(0 0 0 / 7%)',
  },
  '--elevation-raised': {
    dark: '0 8px 22px -4px rgb(0 0 0 / 70%)',
    light: '0 8px 22px -3px rgb(0 0 0 / 20%), 0 2px 5px rgb(0 0 0 / 8%)',
  },
  '--elevation-modal': {
    dark: '0 16px 48px -8px rgb(0 0 0 / 80%)',
    light: '0 16px 48px -6px rgb(0 0 0 / 25%), 0 2px 6px rgb(0 0 0 / 8%)',
  },
}

const SOLID_SURFACES: Record<string, Record<Mode, string>> = {
  '--app-bg': { dark: '#121017', light: '#e6e2ec' },
  '--login-bg-form': { dark: '#1b1922', light: '#f2eff7' },
  '--surface-card': { dark: '#272431', light: '#ffffff' },
  '--surface-light': { dark: '#2f2b3b', light: '#f5f3f9' },
  '--surface-input': { dark: '#343042', light: '#fbfbfd' },
  '--surface-hover': { dark: '#3d384c', light: '#efeef4' },
  '--surface-active': { dark: '#474255', light: '#e7e5ee' },
  '--surface-subtle': { dark: '#211e2b', light: '#f8f6fb' },
}

const VIEWER_BG: Record<Mode, string> = { dark: '#1e1b27', light: '#f7f6fa' }

const STATUSES: Record<string, Record<Mode, string>> = {
  '--success': { dark: '#6ccb8f', light: '#0d6b3f' },
  '--success-bg': { dark: '#6ccb8f24', light: '#0f7a481a' },
  '--error': { dark: '#e46d4c', light: '#a13a1a' },
  '--error-bg': { dark: '#e46d4c1f', light: '#c04a2814' },
  '--error-border': { dark: '#e46d4c52', light: '#c04a2847' },
  '--delete-bg': { dark: '#e46d4c1f', light: '#c04a2814' },
  '--delete-border': { dark: '#e46d4c66', light: '#c04a2852' },
  '--delete-text': { dark: '#e46d4c', light: '#a13a1a' },
}

const ACCENT: Record<Mode, { accent: string; onAccent: string; accentText: string }> = {
  dark: { accent: '#e8c46a', onAccent: '#1f1808', accentText: '#f0d68a' },
  light: { accent: '#8f6410', onAccent: '#ffffff', accentText: '#7a5008' },
}

const LEGACY_TOKENS: string[] = [
  '--accent-active-bg',
  '--accent-fill',
  '--accent-subtle',
  '--accent-text',
  '--app-bg',
  '--border-subtle',
  '--delete-bg',
  '--delete-border',
  '--delete-text',
  '--elevation-card',
  '--elevation-glow',
  '--elevation-inset',
  '--elevation-inset-strong',
  '--elevation-modal',
  '--error',
  '--error-bg',
  '--error-border',
  '--font-body',
  '--font-display',
  '--font-eyebrow',
  '--font-mono',
  '--grid-line',
  '--heading-gradient',
  '--html-bg',
  '--login-accent',
  '--login-accent-hover',
  '--login-bg-form',
  '--login-bg-primary',
  '--login-bg-secondary',
  '--login-text-muted',
  '--login-text-primary',
  '--login-text-secondary',
  '--overlay',
  '--radius-badge',
  '--radius-button',
  '--radius-card',
  '--radius-input',
  '--radius-modal',
  '--surface-active',
  '--surface-hover',
  '--surface-input',
  '--surface-light',
  '--surface-subtle',
  '--text-on-accent',
  '--text-on-accent-fill',
  '--tracking-body',
  '--tracking-eyebrow',
  '--tracking-heading',
  '--weight-display',
]

const LEGACY_RADII: Record<string, Record<string, string>> = {
  night: {
    '--radius-button': 'var(--radius-pill)',
    '--radius-card': '16px',
    '--radius-modal': '16px',
    '--radius-input': '6px',
    '--radius-badge': '6px',
  },
  lime: {
    '--radius-button': '12px',
    '--radius-card': '8px',
    '--radius-modal': '12px',
    '--radius-input': '8px',
    '--radius-badge': '8px',
  },
  spark: {
    '--radius-button': '8px',
    '--radius-card': '16px',
    '--radius-modal': '24px',
    '--radius-input': '8px',
    '--radius-badge': '8px',
  },
  monologue: {
    '--radius-button': 'var(--radius-pill)',
    '--radius-card': '18px',
    '--radius-modal': '24px',
    '--radius-input': '8px',
    '--radius-badge': 'var(--radius-pill)',
  },
}

const LEGACY_FAMILIES: string[] = ['night', 'lime', 'spark', 'monologue']

describe('базовая тема: новые токены', () => {
  it.each(MODES)('объявляет тринадцать новых имён: %s', (mode) => {
    const declarations = baseTheme(mode)
    for (const token of NEW_TOKEN_NAMES) {
      expect(declarations.has(token), `${token} в ${mode}`).toBe(true)
    }
  })

  it.each(MODES)('держит новые цвета листа 01: %s', (mode) => {
    const declarations = baseTheme(mode)
    for (const [token, values] of Object.entries(NEW_COLORS)) {
      expectColor(declarations.get(token), values[mode])
    }
  })

  it.each(MODES)('держит новые размеры и радиусы: %s', (mode) => {
    const declarations = baseTheme(mode)
    for (const [token, value] of Object.entries(NEW_NUMBERS)) {
      expect(declarations.get(token), `${token} в ${mode}`).toBe(value)
    }
  })

  it('совпадает по набору ключей в двух режимах', () => {
    expect([...baseTheme('dark').keys()].sort()).toEqual([...baseTheme('light').keys()].sort())
  })
})

describe('базовая тема: поверхности и акцент', () => {
  it.each(MODES)('делает app-bg сплошным цветом: %s', (mode) => {
    const appBg = baseTheme(mode).get('--app-bg') ?? ''
    expect(appBg).not.toMatch(/gradient/i)
    expect(parseColor(appBg).a).toBe(1)
    expectColor(appBg, SOLID_SURFACES['--app-bg']?.[mode] ?? '')
  })

  it.each(MODES)('делает шесть surface-* и login-bg-form непрозрачными: %s', (mode) => {
    const declarations = baseTheme(mode)
    for (const token of ['--login-bg-form', '--surface-card', '--surface-light', '--surface-input', '--surface-hover', '--surface-active', '--surface-subtle']) {
      const value = declarations.get(token) ?? ''
      expect(value, token).not.toMatch(/gradient/i)
      expect(parseColor(value).a, `${token} непрозрачен`).toBe(1)
      expectColor(value, SOLID_SURFACES[token]?.[mode] ?? '')
    }
  })

  it.each(MODES)('объявляет viewer-bg внутри темы: %s', (mode) => {
    expectColor(baseTheme(mode).get('--viewer-bg'), VIEWER_BG[mode])
  })

  it.each(MODES)('держит псевдонимы accent-fill и text-on-accent-fill: %s', (mode) => {
    const declarations = baseTheme(mode)
    expect(declarations.get('--accent-fill')).toBe('var(--login-accent)')
    expect(declarations.get('--text-on-accent-fill')).toBe('var(--text-on-accent)')
  })
})

describe('базовая тема: тени и радиусы', () => {
  it.each(MODES)('держит семь уровней elevation и glow отдельным токеном: %s', (mode) => {
    const declarations = baseTheme(mode)
    for (const [token, values] of Object.entries(ELEVATION_LEVELS)) {
      expect(normalizeShadow(declarations.get(token) ?? ''), `${token} в ${mode}`).toBe(normalizeShadow(values[mode]))
    }
    const elevationNames = [...declarations.keys()].filter((token) => token.startsWith('--elevation-')).sort()
    expect(elevationNames).toEqual([...Object.keys(ELEVATION_LEVELS), '--elevation-glow'].sort())
  })

  it.each(MODES)('держит радиусы листа 01: %s', (mode) => {
    const declarations = baseTheme(mode)
    expect(declarations.get('--radius-card')).toBe('8px')
    expect(declarations.get('--radius-modal')).toBe('12px')
    expect(declarations.get('--radius-input')).toBe('6px')
    expect(declarations.get('--radius-badge')).toBe('6px')
    expect(declarations.get('--radius-button')).toBe('var(--radius-pill)')
    expect(declarations.get('--radius-card')).not.toBe('16px')
    expect(declarations.get('--radius-modal')).not.toBe('16px')
  })

  it('держит движение листа 01 в глобальном файле', () => {
    const global = readGlobalColors()
    expect(global.get('--duration-fast')).toBe('150ms')
    expect(global.get('--duration-base')).toBe('250ms')
    expect(global.get('--duration-slow')).toBe('400ms')
    expect(global.get('--ease-out')).toBe('cubic-bezier(0.22, 1, 0.36, 1)')
  })
})

describe('базовая тема: статусы', () => {
  it.each(MODES)('держит success, error и delete по A9 и A10: %s', (mode) => {
    const declarations = baseTheme(mode)
    for (const [token, values] of Object.entries(STATUSES)) {
      expectColor(declarations.get(token), values[mode])
    }
  })
})

describe('базовая тема: смена режима', () => {
  it('меняет каждый новый цвет и каждую тень между режимами', () => {
    const dark = baseTheme('dark')
    const light = baseTheme('light')
    for (const token of [...Object.keys(NEW_COLORS), '--viewer-bg']) {
      expect(parseColor(dark.get(token) ?? ''), `${token} различается`).not.toEqual(parseColor(light.get(token) ?? ''))
    }
    for (const token of Object.keys(ELEVATION_LEVELS)) {
      expect(normalizeShadow(dark.get(token) ?? ''), `${token} различается`).not.toBe(normalizeShadow(light.get(token) ?? ''))
    }
  })

  it('не меняет новые размеры и радиусы между режимами', () => {
    const dark = baseTheme('dark')
    const light = baseTheme('light')
    for (const token of Object.keys(NEW_NUMBERS)) {
      expect(dark.get(token), `${token} объявлен в dark`).toBeDefined()
      expect(light.get(token), `${token} объявлен в light`).toBeDefined()
      expect(dark.get(token), `${token} не зависит от режима`).toBe(light.get(token))
    }
  })
})

describe('базовая тема: двухуровневый акцент', () => {
  it.each(MODES)('держит пары текста и заливки: %s', (mode) => {
    const declarations = baseTheme(mode)
    const expected = ACCENT[mode]
    expectColor(declarations.get('--login-accent'), expected.accent)
    expectColor(declarations.get('--text-on-accent'), expected.onAccent)
    expectColor(declarations.get('--accent-text'), expected.accentText)

    const accent = parseColor(declarations.get('--login-accent') ?? '')
    const onAccent = parseColor(declarations.get('--text-on-accent') ?? '')
    const accentText = parseColor(declarations.get('--accent-text') ?? '')
    const form = parseColor(declarations.get('--login-bg-form') ?? '')

    expect(contrast(onAccent, accent), 'текст на акцентной заливке').toBeGreaterThanOrEqual(4.5)
    expect(contrast(accentText, composite(parseColor(declarations.get('--accent-subtle') ?? ''), form)), 'пастель на accent-subtle').toBeGreaterThanOrEqual(4.5)
    expect(contrast(accentText, composite(parseColor(declarations.get('--accent-active-bg') ?? ''), form)), 'пастель на accent-active-bg').toBeGreaterThanOrEqual(4.5)

    if (mode === 'dark') {
      expect(luminance(accent), 'тёмная тема: заливка светлее текста').toBeGreaterThan(luminance(onAccent))
    } else {
      expect(luminance(accent), 'светлая тема: заливка глубже текста').toBeLessThan(luminance(onAccent))
    }
  })
})

describe('базовая тема: согласование фона', () => {
  it.each(MODES)('равняет login-bg-primary, login-bg-secondary и html-bg с app-bg: %s', (mode) => {
    const declarations = baseTheme(mode)
    const appBg = parseColor(declarations.get('--app-bg') ?? '')
    expectColor(declarations.get('--app-bg'), SOLID_SURFACES['--app-bg']?.[mode] ?? '')
    for (const token of ['--login-bg-primary', '--login-bg-secondary', '--html-bg']) {
      expect(parseColor(declarations.get(token) ?? ''), token).toEqual(appBg)
    }
  })
})

describe('легаси-семейства', () => {
  it('сохраняют прежний набор ключей и прежние радиусы', () => {
    for (const family of LEGACY_FAMILIES) {
      for (const mode of MODES) {
        const declarations = readTheme(`${family}-${mode}`)
        expect([...declarations.keys()].sort(), `${family}-${mode} ключи`).toEqual(LEGACY_TOKENS)
        for (const [token, value] of Object.entries(LEGACY_RADII[family] ?? {})) {
          expect(declarations.get(token), `${family}-${mode} ${token}`).toBe(value)
        }
      }
    }
  })

  it('держат пять семейств по два режима, ни одна тема не удалена', () => {
    expect(THEME_FAMILIES).toHaveLength(5)
    expect(THEME_FAMILIES.map((family) => family.id).sort()).toEqual(['default', ...LEGACY_FAMILIES].sort())
    for (const family of THEME_FAMILIES) {
      expect(family.preview.dark, `${family.id} dark`).toBeDefined()
      expect(family.preview.light, `${family.id} light`).toBeDefined()
    }
    for (const family of THEME_FAMILIES) {
      for (const mode of MODES) {
        expect(() => readTheme(`${family.id}-${mode}`), `${family.id}-${mode} существует`).not.toThrow()
      }
    }
  })
})
