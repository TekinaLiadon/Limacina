import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC_DIR = join(process.cwd(), 'src')

const collectSourceFiles = (dir: string): string[] => {
  const files: string[] = []
  for (const entry of readdirSync(dir)) {
    if (entry === '__tests__') continue
    const fullPath = join(dir, entry)
    if (statSync(fullPath).isDirectory()) {
      files.push(...collectSourceFiles(fullPath))
      continue
    }
    if (entry.endsWith('.ts') || entry.endsWith('.vue')) files.push(fullPath)
  }
  return files
}

const exportedNames = (source: string): string[] =>
  [...source.matchAll(/^export\s+(?:interface|type)\s+([A-Za-z0-9_]+)/gm)].map((match) => match[1] ?? '')

const reExportedNames = (source: string, modulePath: string): Set<string> => {
  const escapedPath = modulePath.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const pattern = new RegExp(`export\\s+type\\s*\\{([^}]*)\\}\\s*from\\s+'${escapedPath}'`, 'g')
  const names = new Set<string>()
  for (const match of source.matchAll(pattern)) {
    for (const rawName of (match[1] ?? '').split(',')) {
      const name = rawName.trim()
      if (name) names.add(name)
    }
  }
  return names
}

const layerOf = (relativePath: string): string | null => {
  const [layer] = relativePath.split('/')
  if (!layer || !/^0[1-6]-[a-z-]+$/.test(layer)) return null
  return layer
}

interface CrossLayerImport {
  file: string
  target: string
}

const collectDeepCrossLayerImports = (): CrossLayerImport[] => {
  const violations: CrossLayerImport[] = []
  for (const file of collectSourceFiles(SRC_DIR)) {
    const relativePath = relative(SRC_DIR, file).split('\\').join('/')
    const sourceLayer = layerOf(relativePath)
    if (!sourceLayer) continue
    const source = readFileSync(file, 'utf-8')
    for (const match of source.matchAll(/from\s+['"](@\/[^'"]+)['"]/g)) {
      const target = match[1] ?? ''
      const targetMatch = target.match(/^@\/(0[1-6]-[a-z-]+)(?:\/(.*))?$/)
      if (!targetMatch) continue
      const targetLayer = targetMatch[1] ?? ''
      if (targetLayer === sourceLayer) continue
      const rest = targetMatch[2] ?? ''
      if (!rest || rest === 'api' || rest === 'types') continue
      violations.push({ file: relativePath, target })
    }
  }
  return violations
}

describe('06-shared types barrel', () => {
  const typesIndex = readFileSync(join(SRC_DIR, '06-shared/types/index.ts'), 'utf-8')

  it('re-exports every public type of ipc.ts', () => {
    const ipc = readFileSync(join(SRC_DIR, '06-shared/types/ipc.ts'), 'utf-8')
    const reExported = reExportedNames(typesIndex, './ipc')
    const missing = exportedNames(ipc).filter((name) => !reExported.has(name))

    expect(missing).toEqual([])
  })

  it('re-exports every public type of modrinth.ts', () => {
    const modrinth = readFileSync(join(SRC_DIR, '06-shared/types/modrinth.ts'), 'utf-8')
    const reExported = reExportedNames(typesIndex, './modrinth')
    const missing = exportedNames(modrinth).filter((name) => !reExported.has(name))

    expect(missing).toEqual([])
  })
})

describe('layer import boundaries', () => {
  it('widgets do not import app or pages layers', () => {
    const violations = collectSourceFiles(join(SRC_DIR, '03-widgets'))
      .filter((file) => /from\s+['"]@\/(?:01-app|02-pages)(?:\/|['"])/.test(readFileSync(file, 'utf-8')))
      .map((file) => relative(SRC_DIR, file).split('\\').join('/'))

    expect(violations).toEqual([])
  })

  it('cross-layer imports go through public barrels or sanctioned entry points', () => {
    expect(collectDeepCrossLayerImports()).toEqual([])
  })
})
