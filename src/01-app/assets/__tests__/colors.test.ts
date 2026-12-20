import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const colorsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

type ZToken = { name: string; value: number }

const readZTokens = (): ZToken[] => [...colorsScss.matchAll(/--z-([a-z-]+):\s*(\d+);/g)].map((match) => ({
  name: match[1] ?? '',
  value: Number(match[2]),
}))

const findZToken = (name: string): ZToken => {
  const token = readZTokens().find((entry) => entry.name === name)
  if (!token) throw new Error(`--z-${name} не найден в colors.scss`)
  return token
}

type Rgba = { r: number; g: number; b: number; a: number }

const parseColor = (raw: string): Rgba | null => {
  const value = raw.trim()
  const hex = value.match(/^#([0-9a-f]{6})([0-9a-f]{2})?$/i)
  if (hex) {
    const int = parseInt(hex[1] ?? '', 16)
    const alpha = hex[2] === undefined ? 255 : parseInt(hex[2], 16)
    return { r: (int >> 16) & 255, g: (int >> 8) & 255, b: int & 255, a: alpha }
  }
  const rgb = value.match(/^rgba?\(([^)]+)\)$/i)
  if (!rgb) return null
  const [r, g, b, a] = (rgb[1] ?? '').split(/[,\s/]+/).filter(Boolean)
  if (r === undefined || g === undefined || b === undefined) return null
  const channels = [r, g, b].map(Number)
  if (channels.some((channel) => Number.isNaN(channel))) return null
  const alpha = a === undefined ? 1 : a.endsWith('%') ? Number(a.slice(0, -1)) / 100 : Number(a)
  if (Number.isNaN(alpha)) return null
  return { r: Math.round(channels[0] ?? 0), g: Math.round(channels[1] ?? 0), b: Math.round(channels[2] ?? 0), a: Math.round(alpha * 255) }
}

const readRootDeclarations = (source: string): Map<string, string> => {
  const block = source.match(/:root\s*\{([^}]*)\}/)
  if (!block) throw new Error(':root не найден в colors.scss')
  const declarations = new Map<string, string>()
  for (const match of (block[1] ?? '').matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)) {
    declarations.set(`--${match[1]}`, (match[2] ?? '').trim())
  }
  return declarations
}

const SHEET_01_DARK_COLORS: Record<string, string> = {
  '--surface-card': '#272431',
  '--border-strong': '#ffffff26',
  '--accent-icon-fill': '#e8c46a73',
  '--success': '#6ccb8f',
  '--success-bg': '#6ccb8f24',
}

describe('base theme colors in the global :root', () => {
  const rootDeclarations = readRootDeclarations(colorsScss)

  it.each(Object.entries(SHEET_01_DARK_COLORS))('declares %s with its sheet 01 dark value', (name, expected) => {
    const declared = rootDeclarations.get(name)
    expect(declared, `${name} не объявлен в глобальном :root`).toBeDefined()
    const parsed = parseColor(declared ?? '')
    expect(parsed, `${name}: ${declared ?? ''} не разбирается как цвет`).not.toBeNull()
    expect(parsed, `${name} не совпадает с листом 01`).toEqual(parseColor(expected))
  })

  it('does not declare --viewer-bg globally, it belongs to the theme', () => {
    expect(rootDeclarations.has('--viewer-bg')).toBe(false)
  })
})

describe('z-index scale in colors.scss', () => {
  it('keeps the scale strictly ascending in declaration order', () => {
    const tokens = readZTokens()
    expect(tokens.length).toBeGreaterThan(0)
    for (let i = 1; i < tokens.length; i += 1) {
      const prev = tokens[i - 1]
      const current = tokens[i]
      expect(current?.value ?? 0, `--z-${prev?.name} должен быть меньше --z-${current?.name}`).toBeGreaterThan(
        prev?.value ?? 0,
      )
    }
  })

  it('renders modal popup overlays above the viewer fullscreen', () => {
    expect(findZToken('popup').value).toBeGreaterThan(findZToken('viewer-fullscreen').value)
  })

  it('renders toast notifications above modal popup overlays', () => {
    expect(findZToken('notification').value).toBeGreaterThan(findZToken('popup').value)
  })

  it('renders tooltips above toast notifications', () => {
    expect(findZToken('tooltip').value).toBeGreaterThan(findZToken('notification').value)
  })
})
