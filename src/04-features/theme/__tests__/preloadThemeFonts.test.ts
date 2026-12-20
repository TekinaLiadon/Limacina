import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { preloadThemeFonts } from '../preloadThemeFonts'

const ROOT = process.cwd()

let loaded: string[] = []

const parseFamily = (font: string): string => font.match(/"([^"]+)"/)?.[1] ?? ''
const parseWeight = (font: string): number => Number(font.match(/^(\d+)/)?.[1] ?? Number.NaN)

const facesOf = (slug: string): string => readFileSync(join(ROOT, `src/01-app/assets/fonts/${slug}/fonts.scss`), 'utf-8')

describe('preloadThemeFonts', () => {
  beforeEach(() => {
    loaded = []
    vi.restoreAllMocks()
    Object.defineProperty(document, 'fonts', {
      configurable: true,
      value: {
        load: vi.fn(async (font: string): Promise<unknown[]> => {
          loaded.push(font)
          return []
        }),
      },
    })
  })

  it('предзагружает только семейства базовой темы', async () => {
    await preloadThemeFonts()
    const families = [...new Set(loaded.map(parseFamily))].sort()
    expect(families).toEqual(['Inter', 'JetBrains Mono', 'Onest'])
  })

  it('не предзагружает шрифты легаси-семейств', async () => {
    await preloadThemeFonts()
    const families = new Set(loaded.map(parseFamily))
    expect(families.has('Manrope')).toBe(false)
    expect(families.has('Inter Tight')).toBe(false)
    expect(families.has('Jost')).toBe(false)
  })

  it('дополняет Inter и Onest весами 600 и 700', async () => {
    await preloadThemeFonts()
    for (const family of ['Inter', 'Onest']) {
      const weights = loaded.filter((font) => parseFamily(font) === family).map(parseWeight)
      expect(weights, family).toContain(600)
      expect(weights, family).toContain(700)
    }
  })

  it('оставляет на месте файлы шрифтов легаси-семейств и их @font-face', () => {
    expect(existsSync(join(ROOT, 'src/01-app/assets/fonts/manrope/manrope-400-latin.woff2'))).toBe(true)
    expect(existsSync(join(ROOT, 'src/01-app/assets/fonts/inter-tight/inter-tight-400-latin.woff2'))).toBe(true)
    expect(existsSync(join(ROOT, 'src/01-app/assets/fonts/jost/jost-400-latin.woff2'))).toBe(true)
    expect(facesOf('manrope')).toMatch(/font-family:\s*"?Manrope"?;/)
    expect(facesOf('inter-tight')).toMatch(/font-family:\s*"?Inter Tight"?;/)
    expect(facesOf('jost')).toMatch(/font-family:\s*"?Jost"?;/)
  })
})
