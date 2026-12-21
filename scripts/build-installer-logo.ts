import { mkdir, readFile, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { inflateSync } from 'node:zlib'
import { parseColor, parseThemeTokens, resolveToken } from './build-installer-theme.ts'

const ROOT: string = path.resolve(import.meta.dirname, '..')
const ICON_SOURCE: string = path.join(ROOT, 'src-tauri/icons/64x64.png')
const THEME_SOURCE: string = path.join(ROOT, 'src/01-app/assets/themes/default-dark.scss')
const GLOBAL_SOURCE: string = path.join(ROOT, 'src/01-app/assets/colors.scss')
const OUT_TARGET: string = path.join(ROOT, 'src-tauri/windows/fonts/logo.bmp')

export interface PngImage {
  width: number
  height: number
  pixels: Uint8Array
}

export interface RgbColor {
  r: number
  g: number
  b: number
}

const PNG_SIGNATURE: number[] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]

function readUInt32(data: Uint8Array, offset: number): number {
  return ((data[offset] << 24) | (data[offset + 1] << 16) | (data[offset + 2] << 8) | data[offset + 3]) >>> 0
}

export function decodePng(data: Uint8Array): PngImage {
  for (let i = 0; i < PNG_SIGNATURE.length; i += 1) {
    if (data[i] !== PNG_SIGNATURE[i]) throw new Error('Файл не является PNG')
  }
  let width = 0
  let height = 0
  let bitDepth = 0
  let colorType = -1
  let interlace = 0
  const chunks: Buffer[] = []
  let offset = 8
  while (offset < data.length) {
    const length = readUInt32(data, offset)
    const type = String.fromCharCode(data[offset + 4], data[offset + 5], data[offset + 6], data[offset + 7])
    const start = offset + 8
    if (type === 'IHDR') {
      width = readUInt32(data, start)
      height = readUInt32(data, start + 4)
      bitDepth = data[start + 8]
      colorType = data[start + 9]
      interlace = data[start + 12]
    } else if (type === 'IDAT') {
      chunks.push(Buffer.from(data.subarray(start, start + length)))
    } else if (type === 'IEND') {
      break
    }
    offset = start + length + 4
  }
  if (bitDepth !== 8 || colorType !== 6 || interlace !== 0) {
    throw new Error('Поддерживается только PNG RGBA 8 бит без интерлейса')
  }
  const raw = inflateSync(Buffer.concat(chunks))
  const stride = width * 4
  const pixels = new Uint8Array(stride * height)
  let pos = 0
  for (let y = 0; y < height; y += 1) {
    const filter = raw[pos]
    pos += 1
    const line = raw.subarray(pos, pos + stride)
    pos += stride
    const out = pixels.subarray(y * stride, (y + 1) * stride)
    const prev = y > 0 ? pixels.subarray((y - 1) * stride, y * stride) : null
    for (let x = 0; x < stride; x += 1) {
      const a = x >= 4 ? out[x - 4] : 0
      const b = prev ? prev[x] : 0
      const c = prev && x >= 4 ? prev[x - 4] : 0
      let value = line[x]
      if (filter === 1) value += a
      else if (filter === 2) value += b
      else if (filter === 3) value += (a + b) >> 1
      else if (filter === 4) {
        const p = a + b - c
        const pa = Math.abs(p - a)
        const pb = Math.abs(p - b)
        const pc = Math.abs(p - c)
        value += pa <= pb && pa <= pc ? a : pb <= pc ? b : c
      } else if (filter !== 0) {
        throw new Error(`Неизвестный фильтр PNG: ${filter}`)
      }
      out[x] = value & 0xff
    }
  }
  return { width, height, pixels }
}

export function flattenOnColor(image: PngImage, color: RgbColor): Uint8Array {
  const result = new Uint8Array(image.width * image.height * 3)
  for (let i = 0; i < image.width * image.height; i += 1) {
    const alpha = image.pixels[i * 4 + 3] / 255
    result[i * 3] = Math.round(image.pixels[i * 4] * alpha + color.r * (1 - alpha))
    result[i * 3 + 1] = Math.round(image.pixels[i * 4 + 1] * alpha + color.g * (1 - alpha))
    result[i * 3 + 2] = Math.round(image.pixels[i * 4 + 2] * alpha + color.b * (1 - alpha))
  }
  return result
}

export function encodeBmp32(width: number, height: number, rgb: Uint8Array): Uint8Array {
  const pixelBytes = width * height * 4
  const buffer = Buffer.alloc(54 + pixelBytes)
  buffer.write('BM', 0, 'ascii')
  buffer.writeUInt32LE(54 + pixelBytes, 2)
  buffer.writeUInt32LE(54, 10)
  buffer.writeUInt32LE(40, 14)
  buffer.writeInt32LE(width, 18)
  buffer.writeInt32LE(height, 22)
  buffer.writeUInt16LE(1, 26)
  buffer.writeUInt16LE(32, 28)
  buffer.writeUInt32LE(pixelBytes, 34)
  for (let y = 0; y < height; y += 1) {
    const srcRow = height - 1 - y
    for (let x = 0; x < width; x += 1) {
      const source = (srcRow * width + x) * 3
      const target = 54 + (y * width + x) * 4
      buffer[target] = rgb[source + 2]
      buffer[target + 1] = rgb[source + 1]
      buffer[target + 2] = rgb[source]
      buffer[target + 3] = 0
    }
  }
  return buffer
}

async function main(): Promise<void> {
  const themeScss = await readFile(THEME_SOURCE, 'utf8')
  const globalScss = await readFile(GLOBAL_SOURCE, 'utf8')
  const tokens = parseThemeTokens(themeScss, globalScss)
  const sidebar = parseColor(resolveToken('--login-bg-secondary', tokens))
  const image = decodePng(await readFile(ICON_SOURCE))
  const bmp = encodeBmp32(image.width, image.height, flattenOnColor(image, sidebar))
  await mkdir(path.dirname(OUT_TARGET), { recursive: true })
  await writeFile(OUT_TARGET, bmp)
  console.log(`Логотип установщика → ${OUT_TARGET}: ${image.width}×${image.height}`)
}

if (import.meta.main) {
  await main()
}
