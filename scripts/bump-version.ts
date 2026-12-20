import { execFileSync, spawnSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'

export const VERSION_FILES = {
  packageJson: 'package.json',
  cargoToml: 'src-tauri/Cargo.toml',
  cargoLock: 'Cargo.lock',
  tauriConf: 'src-tauri/tauri.conf.json',
} as const

const VERSION_PATTERN = /^v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?)$/

export interface BumpResult {
  version: string
  files: string[]
  commit: string
  tag: string
}

export function parseVersionArgument(raw: string | undefined): string {
  const trimmed = (raw ?? '').trim()
  const match = VERSION_PATTERN.exec(trimmed)
  if (!match?.[1]) {
    throw new Error('Укажите версию в формате X.Y.Z, например: 0.9.1')
  }
  return match[1]
}

function replaceExactlyOnce(
  content: string,
  pattern: RegExp,
  replacement: string,
  fileName: string,
): string {
  const flags = pattern.flags.includes('g') ? pattern.flags : `${pattern.flags}g`
  const matches = [...content.matchAll(new RegExp(pattern.source, flags))]
  if (matches.length !== 1) {
    throw new Error(`Не найдено единственное поле версии в ${fileName}`)
  }
  return content.replace(pattern, replacement)
}

export function updatePackageVersion(content: string, version: string): string {
  return replaceExactlyOnce(
    content,
    /^(\s*"version"\s*:\s*")[^"]*(")/m,
    `$1${version}$2`,
    VERSION_FILES.packageJson,
  )
}

export function updateTauriVersion(content: string, version: string): string {
  return replaceExactlyOnce(
    content,
    /^(\s*"version"\s*:\s*")[^"]*(")/m,
    `$1${version}$2`,
    VERSION_FILES.tauriConf,
  )
}

export function updateCargoTomlVersion(content: string, version: string): string {
  const newline = content.includes('\r\n') ? '\r\n' : '\n'
  const lines = content.split(/\r?\n/)
  let inPackage = false
  let replacements = 0
  const updated = lines.map((line): string => {
    const trimmed = line.trim()
    if (trimmed === '[package]') {
      inPackage = true
      return line
    }
    if (trimmed.startsWith('[')) {
      inPackage = false
      return line
    }
    if (inPackage && /^version\s*=\s*"[^"]*"/.test(trimmed)) {
      replacements += 1
      return `version = "${version}"`
    }
    return line
  })
  if (replacements !== 1) {
    throw new Error(`Не найдено единственное поле version в секции [package] ${VERSION_FILES.cargoToml}`)
  }
  return updated.join(newline)
}

export function updateCargoLockVersion(content: string, version: string): string {
  return replaceExactlyOnce(
    content,
    /(\[\[package\]\]\r?\nname = "Limacina"\r?\nversion = ")[^"]*(")/,
    `$1${version}$2`,
    VERSION_FILES.cargoLock,
  )
}

function runGit(repoRoot: string, args: string[]): string {
  return execFileSync('git', args, {
    cwd: repoRoot,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  }).trim()
}

function tryGit(repoRoot: string, args: string[]): void {
  try {
    execFileSync('git', args, { cwd: repoRoot, stdio: 'ignore' })
  } catch {
  }
}

export function resolveRepoRoot(cwd: string): string {
  const result = spawnSync('git', ['rev-parse', '--show-toplevel'], {
    cwd,
    encoding: 'utf8',
  })
  if (result.status !== 0) {
    throw new Error('Команда должна запускаться внутри git-репозитория')
  }
  const root = result.stdout.trim()
  if (root === '') {
    throw new Error('Не удалось определить корень git-репозитория')
  }
  return root
}

function ensureVersionFilesClean(repoRoot: string, files: string[]): void {
  for (const file of files) {
    const status = runGit(repoRoot, ['status', '--porcelain', '--', file])
    if (status !== '') {
      throw new Error(`Файл ${file} уже содержит незакоммиченные изменения`)
    }
  }
}

function ensureTagFree(repoRoot: string, tag: string): void {
  const result = spawnSync('git', ['rev-parse', '-q', '--verify', `refs/tags/${tag}`], {
    cwd: repoRoot,
    stdio: 'ignore',
  })
  if (result.status === 0) {
    throw new Error(`Тег ${tag} уже существует`)
  }
}

function readVersionFiles(repoRoot: string): Map<string, string> {
  const contents = new Map<string, string>()
  for (const file of Object.values(VERSION_FILES)) {
    contents.set(file, readFileSync(path.join(repoRoot, file), 'utf8'))
  }
  return contents
}

function buildUpdatedFiles(originals: Map<string, string>, version: string): Map<string, string> {
  const updated = new Map<string, string>()
  updated.set(
    VERSION_FILES.packageJson,
    updatePackageVersion(originals.get(VERSION_FILES.packageJson) ?? '', version),
  )
  updated.set(
    VERSION_FILES.cargoToml,
    updateCargoTomlVersion(originals.get(VERSION_FILES.cargoToml) ?? '', version),
  )
  updated.set(
    VERSION_FILES.cargoLock,
    updateCargoLockVersion(originals.get(VERSION_FILES.cargoLock) ?? '', version),
  )
  updated.set(
    VERSION_FILES.tauriConf,
    updateTauriVersion(originals.get(VERSION_FILES.tauriConf) ?? '', version),
  )
  return updated
}

export function bumpVersion(repoRoot: string, version: string): BumpResult {
  const files = Object.values(VERSION_FILES)
  const tag = `v${version}`
  const message = `chore: Повышение версии до ${version}`
  ensureVersionFilesClean(repoRoot, files)
  ensureTagFree(repoRoot, tag)

  const originals = readVersionFiles(repoRoot)
  const updated = buildUpdatedFiles(originals, version)
  const changed = files.filter((file) => updated.get(file) !== originals.get(file))
  if (changed.length === 0) {
    throw new Error(`Версия ${version} уже установлена во всех файлах`)
  }

  let committed = false
  try {
    for (const file of changed) {
      writeFileSync(path.join(repoRoot, file), updated.get(file) ?? '')
    }
    runGit(repoRoot, ['add', '--', ...changed])
    runGit(repoRoot, ['commit', '-m', message, '--', ...changed])
    committed = true
    const commit = runGit(repoRoot, ['rev-parse', 'HEAD'])
    runGit(repoRoot, ['tag', '-a', tag, '-m', `Release ${version}`])
    return { version, files: changed, commit, tag }
  } catch (error) {
    if (!committed) {
      for (const file of changed) {
        writeFileSync(path.join(repoRoot, file), originals.get(file) ?? '')
      }
      tryGit(repoRoot, ['reset', '--', ...changed])
    }
    throw error
  }
}

function main(): void {
  try {
    const version = parseVersionArgument(process.argv[2])
    const repoRoot = resolveRepoRoot(process.cwd())
    const result = bumpVersion(repoRoot, version)
    console.log(`Версия обновлена до ${result.version}`)
    for (const file of result.files) {
      console.log(`  ${file}`)
    }
    console.log(`Коммит: ${result.commit}`)
    console.log(`Тег: ${result.tag}`)
  } catch (error: unknown) {
    const message = error instanceof Error ? error.message : String(error)
    console.error(`Не удалось поднять версию: ${message}`)
    process.exitCode = 1
  }
}

if (import.meta.main) {
  main()
}
