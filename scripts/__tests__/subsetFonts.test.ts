import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { GROUPS, SOURCES, renderScss } from '../subset-fonts.ts'

const ROOT: string = process.cwd()
const FONTS_DIR: string = join(ROOT, 'src/01-app/assets/fonts')

const generatedScssFiles = (): string[] =>
  readdirSync(FONTS_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => join(FONTS_DIR, entry.name, 'fonts.scss'))

describe('генератор шрифтов', () => {
  it('renderScss не добавляет комментарии', () => {
    const [source] = SOURCES
    const [group] = GROUPS
    if (!source || !group) throw new Error('SOURCES и GROUPS не должны быть пустыми')
    const scss = renderScss(source, [
      {
        weight: 400,
        group,
        file: `${source.slug}-400-${group.name}.woff2`,
        bytes: 1,
      },
    ])
    expect(scss.startsWith('@font-face {')).toBe(true)
    expect(scss).not.toContain('/*')
    expect(scss).not.toContain('*/')
    expect(scss).not.toContain('//')
  })

  it('сгенерированные fonts.scss не содержат комментариев', () => {
    const files = generatedScssFiles()
    expect(files.length).toBeGreaterThan(0)
    for (const file of files) {
      const source = readFileSync(file, 'utf-8')
      expect(source, file).not.toContain('/*')
      expect(source, file).not.toContain('*/')
      expect(source, file).not.toContain('//')
    }
  })
})
