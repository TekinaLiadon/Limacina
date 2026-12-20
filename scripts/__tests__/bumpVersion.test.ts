import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import {
  VERSION_FILES,
  parseVersionArgument,
  updateCargoLockVersion,
  updateCargoTomlVersion,
  updatePackageVersion,
  updateTauriVersion,
} from '../bump-version.ts'

const SCRIPT_PATH = resolve(process.cwd(), 'scripts/bump-version.ts')

const PACKAGE_JSON = `{
  "name": "Limacina-front",
  "private": true,
  "version": "0.9.0",
  "scripts": {
    "build": "vite build"
  }
}
`

const CARGO_TOML = `[package]
name = "Limacina"
version = "0.9.0"
rust-version = "1.99"

[lib]
name = "limacina_lib"

[dependencies]
serde = { version = "0.9.0", features = ["derive"] }
`

const TAURI_CONF = `{
  "productName": "Limacina",
  "version": "0.9.0",
  "identifier": "com.tekina.limacina"
}
`

const CARGO_LOCK = `version = 4

[[package]]
name = "Limacina"
version = "0.9.0"
dependencies = [
 "anyhow",
]

[[package]]
name = "Other"
version = "0.9.0"
`

const REPO_FILES: Record<string, string> = {
  [VERSION_FILES.packageJson]: PACKAGE_JSON,
  [VERSION_FILES.cargoToml]: CARGO_TOML,
  [VERSION_FILES.cargoLock]: CARGO_LOCK,
  [VERSION_FILES.tauriConf]: TAURI_CONF,
}

const git = (root: string, args: string[]): string =>
  execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim()

const writeRepo = (): string => {
  const root = mkdtempSync(join(tmpdir(), 'limacina-bump-'))
  for (const [file, content] of Object.entries(REPO_FILES)) {
    const target = join(root, file)
    mkdirSync(dirname(target), { recursive: true })
    writeFileSync(target, content)
  }
  writeFileSync(join(root, 'other.txt'), 'base\n')
  git(root, ['init', '-q'])
  git(root, ['config', 'user.name', 'Tester'])
  git(root, ['config', 'user.email', 'tester@example.com'])
  git(root, ['add', '.'])
  git(root, ['commit', '-q', '-m', 'init'])
  return root
}

const runCli = (root: string, version: string): { status: number; output: string } => {
  const result = spawnSync('bun', [SCRIPT_PATH, version], {
    cwd: root,
    encoding: 'utf8',
  })
  return {
    status: result.status ?? -1,
    output: `${result.stdout ?? ''}${result.stderr ?? ''}`,
  }
}

const changedFilesInHead = (root: string): string[] =>
  git(root, ['show', '--name-only', '--format=', 'HEAD'])
    .split(/\r?\n/)
    .filter((line) => line !== '')
    .sort()

describe('parseVersionArgument', () => {
  it('принимает X.Y.Z и необязательный префикс v', () => {
    expect(parseVersionArgument('0.9.1')).toBe('0.9.1')
    expect(parseVersionArgument('v1.2.3')).toBe('1.2.3')
    expect(parseVersionArgument('0.9.1-rc.1')).toBe('0.9.1-rc.1')
  })

  it('отклоняет пустую и некорректную версию', () => {
    for (const raw of [undefined, '', '0.9', 'v1', 'latest', '1.2.3.4']) {
      expect(() => parseVersionArgument(raw)).toThrow('X.Y.Z')
    }
  })
})

describe('обновление файлов версии', () => {
  it('меняет версию package.json и сохраняет остальные поля', () => {
    const updated = updatePackageVersion(PACKAGE_JSON, '0.9.1')

    expect(JSON.parse(updated)).toMatchObject({
      name: 'Limacina-front',
      version: '0.9.1',
      scripts: { build: 'vite build' },
    })
  })

  it('меняет версию tauri.conf.json и сохраняет остальные поля', () => {
    const updated = updateTauriVersion(TAURI_CONF, '0.9.1')

    expect(JSON.parse(updated)).toMatchObject({
      productName: 'Limacina',
      version: '0.9.1',
      identifier: 'com.tekina.limacina',
    })
  })

  it('меняет только version в секции [package] Cargo.toml', () => {
    const updated = updateCargoTomlVersion(CARGO_TOML, '0.9.1')

    expect(updated).toContain('version = "0.9.1"')
    expect(updated).toContain('rust-version = "1.99"')
    expect(updated).toContain('serde = { version = "0.9.0", features = ["derive"] }')
  })

  it('меняет только пакет Limacina в Cargo.lock', () => {
    const updated = updateCargoLockVersion(CARGO_LOCK, '0.9.1')

    expect(updated).toContain('name = "Limacina"\nversion = "0.9.1"')
    expect(updated).toContain('name = "Other"\nversion = "0.9.0"')
  })

  it('сохраняет CRLF в Cargo.toml', () => {
    const updated = updateCargoTomlVersion(CARGO_TOML.replaceAll('\n', '\r\n'), '0.9.1')

    expect(updated).toContain('version = "0.9.1"\r\n')
    expect(updated).not.toContain('version = "0.9.1"\n\n')
  })
})

describe('bump-version CLI', () => {
  it('обновляет файлы, коммитит только их и ставит тег', () => {
    const root = writeRepo()
    try {
      writeFileSync(join(root, 'other.txt'), 'staged\n')
      git(root, ['add', 'other.txt'])
      writeFileSync(join(root, 'notes.txt'), 'untracked\n')

      const result = runCli(root, '0.9.1')

      expect(result.status, result.output).toBe(0)
      expect(JSON.parse(readFileSync(join(root, VERSION_FILES.packageJson), 'utf8'))).toMatchObject({
        version: '0.9.1',
      })
      expect(JSON.parse(readFileSync(join(root, VERSION_FILES.tauriConf), 'utf8'))).toMatchObject({
        version: '0.9.1',
      })
      expect(readFileSync(join(root, VERSION_FILES.cargoToml), 'utf8')).toContain(
        'version = "0.9.1"',
      )
      expect(readFileSync(join(root, VERSION_FILES.cargoLock), 'utf8')).toContain(
        'name = "Limacina"\nversion = "0.9.1"',
      )
      expect(changedFilesInHead(root)).toEqual(Object.values(VERSION_FILES).sort())
      expect(git(root, ['log', '-1', '--format=%s'])).toBe('chore: Повышение версии до 0.9.1')
      expect(git(root, ['tag', '--list', 'v0.9.1'])).toBe('v0.9.1')
      expect(git(root, ['rev-list', '-n', '1', 'v0.9.1'])).toBe(git(root, ['rev-parse', 'HEAD']))
      expect(
        git(root, ['for-each-ref', 'refs/tags/v0.9.1', '--format=%(contents:subject)']),
      ).toBe('Release 0.9.1')
      const status = git(root, ['status', '--porcelain'])
      expect(status).toContain('M  other.txt')
      expect(status).toContain('?? notes.txt')
      for (const file of Object.values(VERSION_FILES)) {
        expect(status).not.toContain(file)
      }
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  it('отклоняет некорректную версию без изменений в репозитории', () => {
    const root = writeRepo()
    try {
      const result = runCli(root, 'bad-version')

      expect(result.status).not.toBe(0)
      expect(result.output).toContain('X.Y.Z')
      expect(JSON.parse(readFileSync(join(root, VERSION_FILES.packageJson), 'utf8'))).toMatchObject({
        version: '0.9.0',
      })
      expect(git(root, ['log', '--oneline']).split('\n')).toHaveLength(1)
      expect(git(root, ['tag', '--list'])).toBe('')
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  it('отказывается перезаписывать уже существующий тег', () => {
    const root = writeRepo()
    try {
      git(root, ['tag', '-a', 'v0.9.1', '-m', 'manual'])

      const result = runCli(root, '0.9.1')

      expect(result.status).not.toBe(0)
      expect(result.output).toContain('уже существует')
      expect(JSON.parse(readFileSync(join(root, VERSION_FILES.packageJson), 'utf8'))).toMatchObject({
        version: '0.9.0',
      })
      expect(git(root, ['log', '--oneline']).split('\n')).toHaveLength(1)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  it('отказывается работать с изменённым файлом версии', () => {
    const root = writeRepo()
    try {
      writeFileSync(join(root, VERSION_FILES.packageJson), `${PACKAGE_JSON}   `)

      const result = runCli(root, '0.9.1')

      expect(result.status).not.toBe(0)
      expect(result.output).toContain('незакоммиченные')
      expect(readFileSync(join(root, VERSION_FILES.cargoToml), 'utf8')).toContain(
        'version = "0.9.0"',
      )
      expect(git(root, ['log', '--oneline']).split('\n')).toHaveLength(1)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })

  it('не делает пустой коммит, если версия уже установлена везде', () => {
    const root = writeRepo()
    try {
      const result = runCli(root, '0.9.0')

      expect(result.status).not.toBe(0)
      expect(result.output).toContain('уже установлена')
      expect(git(root, ['log', '--oneline']).split('\n')).toHaveLength(1)
      expect(git(root, ['tag', '--list'])).toBe('')
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  })
})
