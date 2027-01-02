import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const generalScss = readFileSync(join(process.cwd(), 'src/01-app/assets/general.scss'), 'utf-8')

const buttonBlock = (): string => {
  const match = generalScss.match(/\nbutton\s*\{([^}]*)\}/)
  if (!match) throw new Error('Глобальный сброс button не найден в general.scss')
  return match[1] ?? ''
}

describe('global button reset', () => {
  it('inherits typography and paints no native button chrome', () => {
    const body = buttonBlock()

    expect(body).toContain('font: inherit')
    expect(body).toContain('color: inherit')
    expect(body).toContain('border: none')
    expect(body).toContain('background: transparent')
    expect(body).toContain('padding: 0')
    expect(body).toContain('cursor: pointer')
  })

  it('keeps the global paragraph and list resets', () => {
    expect(generalScss).toMatch(/h1,\s*h2,[\s\S]*?p\s*\{[\s\S]*?margin:\s*0/)
    expect(generalScss).toMatch(/ul,\s*li,\s*ol\s*\{[\s\S]*?list-style:\s*none/)
  })
})
