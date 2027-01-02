export const randomId = (): string => `re-${crypto.randomUUID()}`

export function eventRect(event: Event): DOMRect | null {
  const target = event.currentTarget
  if (!(target instanceof HTMLElement)) return null
  return target.getBoundingClientRect()
}

export async function copyToClipboard(text: string): Promise<void> {
  await navigator.clipboard.writeText(text)
}

export function stripAnsi(text: string): string {
  return text
    .replace(/\x1B\[[0-9;]*[a-zA-Z]/g, '')
    .replace(/\x1B\].*?(?:\x07|\x1B\\)/g, '')
    .replace(/[\x00-\x08\x0B\x0C\x0E-\x1F]/g, '')
}

export function joinPath(parent: string, child: string): string {
  const separator = parent.includes('\\') || /^[A-Za-z]:/.test(parent) ? '\\' : '/'
  const trimmed = parent.replace(/[\\/]+$/, '')
  const segments: string[] = []
  for (const segment of child.split(/[\\/]+/)) {
    if (segment === '' || segment === '.') continue
    if (segment === '..') {
      segments.pop()
      continue
    }
    segments.push(segment)
  }
  return `${trimmed}${separator}${segments.join(separator)}`
}

export function stripPathSuffix(path: string, suffix: string): string {
  const escaped = suffix.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const pattern = new RegExp(`[\\\\/]${escaped}$`)
  if (!pattern.test(path)) return path
  const result = path.replace(pattern, '')
  if (/^[A-Za-z]:$/.test(result)) return `${result}\\`
  if (result === '') return path.startsWith('/') ? '/' : '\\'
  return result
}

export function getPathBaseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path
}

export function matchesExtension(name: string, accept: readonly string[]): boolean {
  const lowerName = name.toLowerCase()
  return accept.some((token) => {
    const extension = token.trim().replace(/^\./, '').toLowerCase()
    return lowerName.endsWith(`.${extension}`) || lowerName === extension
  })
}

export function objectKeys<T extends object>(data: T): (keyof T)[] {
  return Object.keys(data) as (keyof T)[]
}
