import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

type KnipConfig = {
  rules?: Record<string, string>
}

const configPath = resolve(process.cwd(), 'knip.json')
const config = JSON.parse(readFileSync(configPath, 'utf8')) as KnipConfig

describe('knip.json', () => {
  it('задаёт всем правилам severity error без warn и off', () => {
    const entries = Object.entries(config.rules ?? {})
    expect(entries.length).toBeGreaterThan(0)
    expect(entries.every(([, severity]) => severity === 'error')).toBe(true)
  })

  it('включает правила files, dependencies, devDependencies и unlisted', () => {
    for (const rule of ['files', 'dependencies', 'devDependencies', 'unlisted']) {
      expect(config.rules?.[rule]).toBe('error')
    }
  })
})
