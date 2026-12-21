const INVALID_JSON_MESSAGE = 'Файл .bbmodel не является корректным JSON'
const DAMAGED_MESSAGE = 'Файл .bbmodel повреждён'

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

export function nameOf(value: Record<string, unknown>, fallback: string): string {
  const { name } = value
  return typeof name === 'string' && name.trim() !== '' ? name : fallback
}

export function requireNumber(value: unknown, label: string): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    throw new Error(`${DAMAGED_MESSAGE}: ${label} должен быть числом`)
  }
  return value
}

export function requireVec3(value: unknown, label: string): { x: number; y: number; z: number } {
  if (!Array.isArray(value) || value.length < 3) {
    throw new Error(`${DAMAGED_MESSAGE}: ${label} должен быть тройкой координат`)
  }
  const [x, y, z] = value
  return { x: requireNumber(x, label), y: requireNumber(y, label), z: requireNumber(z, label) }
}

export function parseJsonRecord(data: Uint8Array): Record<string, unknown> {
  let parsed: unknown
  try {
    parsed = JSON.parse(new TextDecoder().decode(data))
  } catch {
    throw new Error(INVALID_JSON_MESSAGE)
  }
  if (!isRecord(parsed)) throw new Error(INVALID_JSON_MESSAGE)
  return parsed
}
