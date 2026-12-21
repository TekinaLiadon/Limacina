const PNG_SIGNATURE: readonly number[] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]

export function hasPngSignature(bytes: Uint8Array): boolean {
  return PNG_SIGNATURE.every((byte, index) => bytes[index] === byte)
}

export function decodePngDataUrl(source: string, name: string): Uint8Array {
  const comma = source.indexOf(',')
  const base64 = comma >= 0 ? source.slice(comma + 1) : source
  let bytes: Uint8Array
  try {
    bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))
  } catch {
    throw new Error(`Текстура "${name}" повреждена`)
  }
  if (!hasPngSignature(bytes)) throw new Error(`Текстура "${name}" не является PNG-изображением`)
  return bytes
}

export function readPngSize(png: Uint8Array): { w: number; h: number } {
  if (!hasPngSignature(png) || png.length < 24) throw new Error('Некорректный skin.png в файле проекта')
  const byte = (i: number): number => png[i] ?? 0
  const w = (byte(16) << 24) | (byte(17) << 16) | (byte(18) << 8) | byte(19)
  const h = (byte(20) << 24) | (byte(21) << 16) | (byte(22) << 8) | byte(23)
  return { w, h }
}
