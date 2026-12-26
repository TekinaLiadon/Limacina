import { readFile, writeFile } from 'node:fs/promises'
import path from 'node:path'

const THEME_ID: string = 'default-dark'
const THEME_SOURCE: string = `src/01-app/assets/themes/${THEME_ID}.scss`
const GLOBAL_SOURCE: string = 'src/01-app/assets/colors.scss'
const OUT_TARGET: string = 'src-tauri/windows/theme.nsh'
const THEME_SELECTOR: string = `[data-theme="${THEME_ID}"]`
const GLOBAL_SELECTOR: string = ':root'

interface Rgb {
  r: number
  g: number
  b: number
}

interface Rgba extends Rgb {
  alpha: number
}

interface ColorRecipe {
  name: string
  token: string
  background?: string
}

type TokenMap = Map<string, string>

const COLOR_RECIPES: ColorRecipe[] = [
  { name: 'WINDOW', token: '--html-bg' },
  { name: 'SIDEBAR', token: '--login-bg-secondary' },
  { name: 'SIDEBAR_LINE', token: '--border-subtle', background: 'WINDOW' },
  { name: 'SIDEBAR_ACTIVE', token: '--accent-active-bg', background: 'SIDEBAR' },
  { name: 'SIDEBAR_IDLE', token: '--border-subtle', background: 'SIDEBAR' },
  { name: 'TEXT', token: '--login-text-primary' },
  { name: 'BODY', token: '--login-text-secondary' },
  { name: 'MUTED', token: '--login-text-muted' },
  { name: 'ACCENT', token: '--login-accent' },
  { name: 'ACCENT_HOVER', token: '--login-accent-hover' },
  { name: 'ACCENT_TEXT', token: '--accent-text' },
  { name: 'ON_ACCENT', token: '--text-on-accent' },
  { name: 'CONTROL', token: '--surface-light', background: 'WINDOW' },
  { name: 'CONTROL_HOVER', token: '--surface-hover', background: 'CONTROL' },
  { name: 'CONTROL_ACTIVE', token: '--surface-active', background: 'CONTROL' },
  { name: 'CONTROL_BORDER', token: '--surface-active', background: 'WINDOW' },
  { name: 'PANEL', token: '--surface-subtle', background: 'WINDOW' },
  { name: 'TRACK', token: '--border-subtle', background: 'WINDOW' },
  { name: 'ERROR', token: '--error' },
  { name: 'ERROR_BG', token: '--error-bg', background: 'WINDOW' },
  { name: 'ERROR_BORDER', token: '--error-border', background: 'WINDOW' },
]

const RADII: [string, string][] = [
  ['BUTTON', '--radius-button'],
  ['INPUT', '--radius-input'],
  ['BADGE', '--radius-badge'],
]

const HEX_COLOR: RegExp = /^#(?:[0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i
const RGB_COLOR: RegExp =
  /^rgba?\(\s*([\d.]+)\s*[, ]\s*([\d.]+)\s*[, ]\s*([\d.]+)\s*(?:[,/]\s*([\d.]+)(%?)\s*)?\)$/i
const VAR_REFERENCE: RegExp = /^var\((--[\w-]+)\)$/

function channel(value: string, max: number): number {
  const parsed = Number.parseFloat(value)
  if (!Number.isFinite(parsed) || parsed < 0 || parsed > max) {
    throw new Error(`Некорректный канал цвета: ${value}`)
  }
  return parsed
}

export function parseColor(value: string): Rgba {
  const trimmed = value.trim()
  if (HEX_COLOR.test(trimmed)) {
    const hex = trimmed.slice(1)
    const full =
      hex.length === 3
        ? hex
            .split('')
            .map((digit) => digit + digit)
            .join('')
        : hex
    const alpha = full.length === 8 ? Number.parseInt(full.slice(6, 8), 16) / 255 : 1
    return {
      r: Number.parseInt(full.slice(0, 2), 16),
      g: Number.parseInt(full.slice(2, 4), 16),
      b: Number.parseInt(full.slice(4, 6), 16),
      alpha,
    }
  }
  const match = RGB_COLOR.exec(trimmed)
  if (match === null) {
    throw new Error(`Неподдерживаемый цвет: ${trimmed}`)
  }
  const [, red, green, blue, alphaRaw, alphaUnit] = match
  const alpha =
    alphaRaw === undefined
      ? 1
      : alphaUnit === '%'
        ? channel(alphaRaw, 100) / 100
        : channel(alphaRaw, 1)
  return {
    r: channel(red ?? '', 255),
    g: channel(green ?? '', 255),
    b: channel(blue ?? '', 255),
    alpha,
  }
}

export function compositeOver(foreground: Rgba, background: Rgb): Rgb {
  return {
    r: Math.round(foreground.r * foreground.alpha + background.r * (1 - foreground.alpha)),
    g: Math.round(foreground.g * foreground.alpha + background.g * (1 - foreground.alpha)),
    b: Math.round(foreground.b * foreground.alpha + background.b * (1 - foreground.alpha)),
  }
}

export function toHex(color: Rgb): string {
  const part = (value: number): string =>
    Math.round(value).toString(16).padStart(2, '0').toUpperCase()
  return `0x${part(color.r)}${part(color.g)}${part(color.b)}`
}

export function toColorRef(color: Rgb): string {
  return toHex({ r: color.b, g: color.g, b: color.r })
}

export function parseDeclarations(block: string): TokenMap {
  const tokens: TokenMap = new Map()
  const source = block.replace(/\/\*[\s\S]*?\*\//g, '')
  let depth = 0
  let start = 0
  const commit = (end: number): void => {
    const raw = source.slice(start, end).trim()
    const colon = raw.indexOf(':')
    if (raw.startsWith('--') && colon !== -1) {
      tokens.set(raw.slice(0, colon).trim(), raw.slice(colon + 1).trim())
    }
    start = end + 1
  }
  for (let index = 0; index < source.length; index += 1) {
    const char = source.charAt(index)
    if (char === '(') depth += 1
    if (char === ')') depth -= 1
    if (char === ';' && depth === 0) commit(index)
  }
  commit(source.length)
  return tokens
}

function extractBlocks(source: string, selector: string): string[] {
  const blocks: string[] = []
  let cursor = 0
  for (;;) {
    const start = source.indexOf(selector, cursor)
    if (start === -1) break
    const open = source.indexOf('{', start)
    let depth = 0
    let end = -1
    for (let index = open; index < source.length; index += 1) {
      const char = source.charAt(index)
      if (char === '{') depth += 1
      if (char === '}') {
        depth -= 1
        if (depth === 0) {
          end = index
          break
        }
      }
    }
    if (open === -1 || end === -1) {
      throw new Error(`Не закрыт блок ${selector}`)
    }
    blocks.push(source.slice(open + 1, end))
    cursor = end + 1
  }
  return blocks
}

export function parseThemeTokens(themeScss: string, globalScss: string): TokenMap {
  const tokens: TokenMap = new Map()
  for (const block of extractBlocks(globalScss, GLOBAL_SELECTOR)) {
    for (const [name, value] of parseDeclarations(block)) tokens.set(name, value)
  }
  const themeBlocks = extractBlocks(themeScss, THEME_SELECTOR)
  if (themeBlocks.length === 0) {
    throw new Error(`В теме нет блока ${THEME_SELECTOR}`)
  }
  for (const block of themeBlocks) {
    for (const [name, value] of parseDeclarations(block)) tokens.set(name, value)
  }
  return tokens
}

export function resolveToken(name: string, tokens: TokenMap): string {
  const value = tokens.get(name)
  if (value === undefined) {
    throw new Error(`В теме нет токена ${name}`)
  }
  const reference = VAR_REFERENCE.exec(value)?.[1]
  return reference === undefined ? value : resolveToken(reference, tokens)
}

function parseLength(value: string): string {
  const match = /^([\d.]+)px$/.exec(value.trim())
  const amount = match?.[1]
  if (amount === undefined) {
    throw new Error(`Ожидалась длина в px, получено: ${value}`)
  }
  return Number.parseFloat(amount).toString()
}

export function renderTheme(themeScss: string, globalScss: string): string {
  const tokens = parseThemeTokens(themeScss, globalScss)
  const colors: Map<string, Rgb> = new Map()
  const lines: string[] = ['!ifndef LIMA_THEME_NSH', '!define LIMA_THEME_NSH']
  for (const recipe of COLOR_RECIPES) {
    const parsed = parseColor(resolveToken(recipe.token, tokens))
    const base = recipe.background ?? 'WINDOW'
    const background =
      recipe.background === undefined && parsed.alpha === 1 ? undefined : colors.get(base)
    if (background === undefined && (recipe.background !== undefined || parsed.alpha !== 1)) {
      throw new Error(`Цвет ${recipe.name} полупрозрачный, но фон ${base} ещё не известен`)
    }
    const color = background === undefined ? parsed : compositeOver(parsed, background)
    colors.set(recipe.name, color)
    lines.push(
      `!define LIMA_COLOR_${recipe.name} "${toHex(color)}"`,
      `!define LIMA_COLOR_${recipe.name}_REF "${toColorRef(color)}"`,
    )
  }
  for (const [name, token] of RADII) {
    lines.push(`!define LIMA_RADIUS_${name} "${parseLength(resolveToken(token, tokens))}"`)
  }
  lines.push('!endif')
  return `${lines.join('\n')}\n`
}

async function main(): Promise<void> {
  const root: string = path.resolve(import.meta.dirname, '..')
  const [themeScss, globalScss] = await Promise.all([
    readFile(path.join(root, THEME_SOURCE), 'utf8'),
    readFile(path.join(root, GLOBAL_SOURCE), 'utf8'),
  ])
  const rendered = renderTheme(themeScss, globalScss)
  await writeFile(path.join(root, OUT_TARGET), rendered)
  console.log(
    `Тема установщика (${THEME_ID}) → ${OUT_TARGET}: ${COLOR_RECIPES.length} цветов, ${RADII.length} радиуса`,
  )
}

if (import.meta.main) await main()
