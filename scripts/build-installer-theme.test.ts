import { readFileSync } from 'node:fs'
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import {
  compositeOver,
  parseColor,
  parseDeclarations,
  parseThemeTokens,
  renderTheme,
  resolveToken,
  toColorRef,
  toHex,
} from './build-installer-theme'

const ROOT: string = process.cwd()
const realTheme: string = readFileSync(
  path.join(ROOT, 'src/01-app/assets/themes/default-dark.scss'),
  'utf8',
)
const realGlobal: string = readFileSync(
  path.join(ROOT, 'src/01-app/assets/colors.scss'),
  'utf8',
)

const SAMPLE: string = `[data-theme="other"] {
  --html-bg: #ffffff;
}

[data-theme="default-dark"] {
  --radius-button: var(--radius-pill);
  --html-bg: #05060f;
  --login-accent: #663af3;
  --accent-active-bg: rgb(102 58 243 / 26%);
  --app-bg:
    radial-gradient(120% 90% at 50% -20%, rgb(124 145 182 / 22%) 0%, transparent 60%),
    linear-gradient(180deg, #05060f 0%, #05060f 100%);
  --login-text-primary: var(--html-bg);
}`

const SAMPLE_GLOBAL: string = `:root {
  --radius-pill: 999px;
  --space-4: 16px;
}

:root {
  --radius-pill: 100px;
}`

describe('parseColor', () => {
  it('читает шестизначный hex', () => {
    expect(parseColor('#05060f')).toEqual({ r: 5, g: 6, b: 15, alpha: 1 })
  })

  it('читает короткий hex', () => {
    expect(parseColor('#fff')).toEqual({ r: 255, g: 255, b: 255, alpha: 1 })
  })

  it('читает hex с альфой', () => {
    expect(parseColor('#11223380')).toEqual({ r: 17, g: 34, b: 51, alpha: 128 / 255 })
  })

  it('читает современный rgb с процентной альфой', () => {
    expect(parseColor('rgb(186 215 247 / 12%)')).toEqual({
      r: 186,
      g: 215,
      b: 247,
      alpha: 0.12,
    })
  })

  it('читает rgb с дробной альфой и запятыми', () => {
    expect(parseColor('rgba(1, 2, 3, 0.25)')).toEqual({
      r: 1,
      g: 2,
      b: 3,
      alpha: 0.25,
    })
  })

  it('читает rgb без альфы', () => {
    expect(parseColor('rgb(5 6 15)')).toEqual({ r: 5, g: 6, b: 15, alpha: 1 })
  })

  it('бросает ошибку на непонятном значении', () => {
    expect(() => parseColor('transparent')).toThrow('transparent')
    expect(() => parseColor('var(--x)')).toThrow('var(--x)')
  })
})

describe('compositeOver', () => {
  it('непрозрачный цвет не меняется', () => {
    expect(compositeOver({ r: 10, g: 20, b: 30, alpha: 1 }, { r: 0, g: 0, b: 0 })).toEqual({
      r: 10,
      g: 20,
      b: 30,
    })
  })

  it('полностью прозрачный цвет даёт фон', () => {
    expect(compositeOver({ r: 10, g: 20, b: 30, alpha: 0 }, { r: 1, g: 2, b: 3 })).toEqual({
      r: 1,
      g: 2,
      b: 3,
    })
  })

  it('смешивает линии и поверхности так же, как раньше посчитано руками', () => {
    expect(
      compositeOver(parseColor('rgb(186 215 247 / 12%)'), parseColor('#05060f')),
    ).toEqual({ r: 27, g: 31, b: 43 })
    expect(
      compositeOver(parseColor('rgb(102 58 243 / 26%)'), parseColor('#0b0e1c')),
    ).toEqual({ r: 35, g: 25, b: 84 })
    expect(
      compositeOver(parseColor('rgb(186 214 247 / 6%)'), parseColor('#05060f')),
    ).toEqual({ r: 16, g: 18, b: 29 })
  })
})

describe('toHex и toColorRef', () => {
  it('hex дополняется нулями и пишется заглавными', () => {
    expect(toHex({ r: 5, g: 6, b: 15 })).toBe('0x05060F')
  })

  it('COLORREF меняет местами красный и синий', () => {
    expect(toColorRef({ r: 102, g: 58, b: 243 })).toBe('0xF33A66')
  })
})

describe('parseDeclarations', () => {
  it('разбирает объявления и не путает точку с запятой внутри скобок', () => {
    const tokens = parseDeclarations(
      '  --a: 1px; --b: rgb(1 2 3 / 4%); --c:\n    linear-gradient(90deg, red 0%; blue 100%),\n    #fff; --d: var(--a)',
    )

    expect(tokens.get('--a')).toBe('1px')
    expect(tokens.get('--b')).toBe('rgb(1 2 3 / 4%)')
    expect(tokens.get('--c')).toBe(
      'linear-gradient(90deg, red 0%; blue 100%),\n    #fff',
    )
    expect(tokens.get('--d')).toBe('var(--a)')
  })

  it('игнорирует комментарии и обычные свойства', () => {
    const tokens = parseDeclarations('color: red; /* --x: 1; */ --y: 2;')

    expect(tokens.has('color')).toBe(false)
    expect(tokens.has('--x')).toBe(false)
    expect(tokens.get('--y')).toBe('2')
  })
})

describe('parseThemeTokens', () => {
  it('берёт только нужную тему, глобальные токены и последний :root побеждает', () => {
    const tokens = parseThemeTokens(SAMPLE, SAMPLE_GLOBAL)

    expect(tokens.get('--html-bg')).toBe('#05060f')
    expect(tokens.get('--radius-pill')).toBe('100px')
    expect(tokens.get('--space-4')).toBe('16px')
  })

  it('бросает ошибку, когда тема не найдена', () => {
    expect(() => parseThemeTokens(SAMPLE_GLOBAL, SAMPLE_GLOBAL)).toThrow('default-dark')
  })
})

describe('resolveToken', () => {
  it('идёт по цепочке var()', () => {
    const tokens = parseThemeTokens(SAMPLE, SAMPLE_GLOBAL)

    expect(resolveToken('--radius-button', tokens)).toBe('100px')
    expect(resolveToken('--login-text-primary', tokens)).toBe('#05060f')
  })

  it('бросает ошибку с именем отсутствующего токена', () => {
    expect(() => resolveToken('--nope', new Map())).toThrow('--nope')
  })
})

describe('renderTheme', () => {
  it('воспроизводит палитру установщика из токенов default-dark', () => {
    const rendered = renderTheme(realTheme, realGlobal)

    expect(rendered).toContain('!define LIMA_COLOR_WINDOW "0x121017"')
    expect(rendered).toContain('!define LIMA_COLOR_WINDOW_REF "0x171012"')
    expect(rendered).toContain('!define LIMA_COLOR_SIDEBAR "0x121017"')
    expect(rendered).toContain('!define LIMA_COLOR_SIDEBAR_LINE "0x252329"')
    expect(rendered).toContain('!define LIMA_COLOR_SIDEBAR_ACTIVE "0x302923"')
    expect(rendered).toContain('!define LIMA_COLOR_TEXT "0xF4EFE6"')
    expect(rendered).toContain('!define LIMA_COLOR_MUTED "0xABA2AD"')
    expect(rendered).toContain('!define LIMA_COLOR_ACCENT "0xE8C46A"')
    expect(rendered).toContain('!define LIMA_COLOR_ACCENT_REF "0x6AC4E8"')
    expect(rendered).toContain('!define LIMA_COLOR_ON_ACCENT "0x1F1808"')
    expect(rendered).toContain('!define LIMA_COLOR_CONTROL "0x2F2B3B"')
    expect(rendered).toContain('!define LIMA_COLOR_ERROR "0xE46D4C"')
    expect(rendered).toContain('!define LIMA_RADIUS_BUTTON "999"')
    expect(rendered).toContain('!define LIMA_RADIUS_INPUT "6"')
  })

  it('для каждого цвета выдаёт парный COLORREF с переставленными байтами', () => {
    const lines = renderTheme(realTheme, realGlobal).split('\n')
    const colors = lines.filter((line) =>
      /^!define LIMA_COLOR_[A-Z_]+ "0x[0-9A-F]{6}"$/.test(line),
    )
    const base = colors.filter((line) => !line.includes('_REF "'))

    expect(base.length).toBeGreaterThan(10)
    expect(colors.length).toBe(base.length * 2)
    for (const line of base) {
      const [, name] = line.split(' ')
      const value = line.slice(-9, -1)
      const swapped = `0x${value.slice(6, 8)}${value.slice(4, 6)}${value.slice(2, 4)}`
      expect(lines).toContain(`!define ${name}_REF "${swapped}"`)
    }
  })

  it('оборачивает файл в защиту от повторного включения', () => {
    const rendered = renderTheme(realTheme, realGlobal)

    expect(rendered.startsWith('!ifndef LIMA_THEME_NSH\n!define LIMA_THEME_NSH\n')).toBe(true)
    expect(rendered.trimEnd().endsWith('!endif')).toBe(true)
    expect(rendered).not.toMatch(/;\s*$/m)
  })

  it('бросает ошибку с именем токена, которого нет в теме', () => {
    expect(() => renderTheme(SAMPLE, SAMPLE_GLOBAL)).toThrow('--login-bg-secondary')
  })
})
