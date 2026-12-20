import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { beforeAll, describe, expect, it } from 'vitest'

type Rgba = { r: number; g: number; b: number; a: number }
type AuditModule = {
  parseColor: (raw: string) => Rgba | null
  composite: (top: Rgba, bottom: Rgba) => Rgba
  luminance: (color: Rgba) => number
  contrastRatio: (foreground: Rgba, background: Rgba) => number
}

let audit: AuditModule
let importOutput = ''

beforeAll(async () => {
  const { log } = console
  const chunks: string[] = []
  console.log = (...args: unknown[]): void => {
    chunks.push(args.map(String).join(' '))
  }
  try {
    audit = (await import('../contrast-audit.mjs')) as unknown as AuditModule
  } finally {
    console.log = log
  }
  importOutput = chunks.join('\n')
})

describe('побочные эффекты импорта', () => {
  it('импорт модуля не запускает прогон аудита', () => {
    expect(importOutput).toBe('')
  })
})

const mustParse = (raw: string): Rgba => {
  const color = audit.parseColor(raw)
  if (!color) throw new Error(`цвет не разобран: ${raw}`)
  return color
}

const ratioOver = (foreground: string, background: string, base: string): number =>
  audit.contrastRatio(mustParse(foreground), audit.composite(mustParse(background), mustParse(base)))

const writeProject = (themes: Record<string, string>): string => {
  const root = mkdtempSync(join(tmpdir(), 'contrast-audit-'))
  mkdirSync(join(root, 'scripts'), { recursive: true })
  const themesDir = join(root, 'src/01-app/assets/themes')
  mkdirSync(themesDir, { recursive: true })
  for (const [name, body] of Object.entries(themes)) {
    writeFileSync(join(themesDir, `${name}.scss`), `[data-theme="${name}"] {\n${body}\n}\n`)
  }
  return root
}

const runAudit = (themes: Record<string, string>): { status: number; output: string } => {
  const root = writeProject(themes)
  const scriptPath = join(process.cwd(), 'scripts/contrast-audit.mjs')
  try {
    const output = execFileSync(process.execPath, [scriptPath], { cwd: root, encoding: 'utf8', stdio: 'pipe', timeout: 30000 })
    return { status: 0, output }
  } catch (error: unknown) {
    const failure = error as { status?: number; stdout?: string; stderr?: string }
    return { status: failure.status ?? -1, output: `${failure.stdout ?? ''}${failure.stderr ?? ''}` }
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
}

const PASSING_DECLARATIONS: string = `${[
  '--login-bg-primary: #000000',
  '--login-bg-secondary: #000000',
  '--login-bg-form: #000000',
  '--app-bg: #000000',
  '--html-bg: #000000',
  '--surface-card: #000000',
  '--surface-subtle: #000000',
  '--surface-light: #000000',
  '--surface-input: #000000',
  '--surface-hover: #000000',
  '--surface-active: #000000',
  '--accent-active-bg: #000000',
  '--accent-subtle: #000000',
  '--error-bg: #000000',
  '--delete-bg: #000000',
  '--success-bg: #000000',
  '--login-text-primary: #ffffff',
  '--login-text-secondary: #ffffff',
  '--login-text-muted: #ffffff',
  '--accent-text: #ffffff',
  '--error: #ffffff',
  '--delete-text: #ffffff',
  '--success: #ffffff',
  '--accent-fill: #ffffff',
  '--text-on-accent-fill: #000000',
  '--login-accent: #ffffff',
  '--login-accent-hover: #ffffff',
  '--text-on-accent: #000000',
].join('; ')};`

const withOverride = (declarations: string, override: string): string => `${declarations} ${override};`

const PASSING_THEMES: Record<string, string> = {
  'default-dark': PASSING_DECLARATIONS,
  'default-light': PASSING_DECLARATIONS,
}

const FAILING_THEMES: Record<string, string> = {
  'default-dark': withOverride(PASSING_DECLARATIONS, '--login-text-primary: #111111'),
  'default-light': withOverride(PASSING_DECLARATIONS, '--login-text-primary: #111111'),
}

describe('parseColor', () => {
  it('разбирает шестизначный hex как непрозрачный цвет', () => {
    expect(audit.parseColor('#121017')).toEqual({ r: 18, g: 16, b: 23, a: 1 })
  })

  it('разбирает трёхзначный hex', () => {
    expect(audit.parseColor('#abc')).toEqual({ r: 170, g: 187, b: 204, a: 1 })
  })

  it('разбирает восьмизначный hex как четыре канала с альфой', () => {
    expect(audit.parseColor('#e8c46a29')).toEqual({ r: 232, g: 196, b: 106, a: 41 / 255 })
    expect(audit.parseColor('#ffffff26')).toEqual({ r: 255, g: 255, b: 255, a: 38 / 255 })
  })

  it('разбирает процент альфы в rgb', () => {
    expect(audit.parseColor('rgb(228 109 76 / 12%)')).toEqual({ r: 228, g: 109, b: 76, a: 0.12 })
  })

  it('разбирает процент альфы в rgba', () => {
    expect(audit.parseColor('rgba(228, 109, 76, 10%)')).toEqual({ r: 228, g: 109, b: 76, a: 0.1 })
    expect(audit.parseColor('rgba(232 196 106 / 29%)')).toEqual({ r: 232, g: 196, b: 106, a: 0.29 })
  })

  it('разбирает rgb без альфы как непрозрачный', () => {
    expect(audit.parseColor('rgb(255 255 255)')).toEqual({ r: 255, g: 255, b: 255, a: 1 })
  })
})

describe('luminance и composite', () => {
  it('даёт крайние значения для белого и чёрного', () => {
    expect(audit.luminance({ r: 255, g: 255, b: 255, a: 1 })).toBeCloseTo(1, 5)
    expect(audit.luminance({ r: 0, g: 0, b: 0, a: 1 })).toBeCloseTo(0, 5)
  })

  it('накладывает полупрозрачный верхний слой на нижний', () => {
    expect(audit.composite({ r: 0, g: 0, b: 0, a: 0.5 }, { r: 200, g: 100, b: 50, a: 1 })).toEqual({
      r: 100,
      g: 50,
      b: 25,
      a: 1,
    })
  })
})

describe('contrastRatio', () => {
  it('даёт 21 для чёрного на белом', () => {
    expect(audit.contrastRatio(mustParse('#000000'), mustParse('#ffffff'))).toBeCloseTo(21, 5)
  })

  it('не зависит от порядка аргументов', () => {
    expect(audit.contrastRatio(mustParse('#ffffff'), mustParse('#000000'))).toBeCloseTo(21, 5)
  })
})

describe('код выхода прогона', () => {
  it('возвращает 0 на проходном наборе', () => {
    const result = runAudit(PASSING_THEMES)
    expect(result.status, result.output).toBe(0)
  })

  it('возвращает 1 на подсаженном hard-провале', () => {
    const result = runAudit(FAILING_THEMES)
    expect(result.status, result.output).toBe(1)
  })

  it('считает только базовую тему и не аудирует легаси-семейства', () => {
    const result = runAudit({
      ...PASSING_THEMES,
      'night-dark': withOverride(PASSING_DECLARATIONS, '--login-text-primary: #111111'),
    })
    expect(result.output).toContain('## default-dark')
    expect(result.output).toContain('## default-light')
    expect(result.output).not.toContain('night-dark')
    expect(result.status).toBe(0)
  })
})

describe('явные пары статусов из A9 и A10', () => {
  it('держит светлый success на плашке над формой и над карточкой', () => {
    expect(ratioOver('#0d6b3f', '#0f7a481a', '#f2eff7')).toBeGreaterThanOrEqual(4.5)
    expect(ratioOver('#0d6b3f', '#0f7a481a', '#f2eff7')).toBeCloseTo(5.05, 1)
    expect(ratioOver('#0d6b3f', '#0f7a481a', '#ffffff')).toBeGreaterThanOrEqual(4.5)
    expect(ratioOver('#0d6b3f', '#0f7a481a', '#ffffff')).toBeCloseTo(5.7, 1)
  })

  it('держит светлые error и delete на плашке над формой и над app-bg', () => {
    expect(ratioOver('#a13a1a', '#c04a2814', '#f2eff7')).toBeGreaterThanOrEqual(4.5)
    expect(ratioOver('#a13a1a', '#c04a2814', '#f2eff7')).toBeCloseTo(5.32, 1)
    expect(ratioOver('#a13a1a', '#c04a2814', '#e6e2ec')).toBeGreaterThanOrEqual(4.5)
    expect(ratioOver('#a13a1a', '#c04a2814', '#e6e2ec')).toBeCloseTo(4.76, 1)
  })

  it('держит тёмные success и error на своих плашках над формой', () => {
    expect(ratioOver('#6ccb8f', '#6ccb8f24', '#1b1922')).toBeGreaterThanOrEqual(4.5)
    expect(ratioOver('#6ccb8f', '#6ccb8f24', '#1b1922')).toBeCloseTo(6.68, 1)
    expect(ratioOver('#e46d4c', '#e46d4c1f', '#1b1922')).toBeGreaterThanOrEqual(4.5)
    expect(ratioOver('#e46d4c', '#e46d4c1f', '#1b1922')).toBeCloseTo(4.67, 1)
  })
})
