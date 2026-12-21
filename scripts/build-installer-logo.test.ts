import { readFile } from 'node:fs/promises'
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import { decodePng, encodeBmp32, flattenOnColor } from './build-installer-logo'

const ROOT: string = process.cwd()
const ICON_PATH: string = path.join(ROOT, 'src-tauri/icons/64x64.png')

describe('decodePng', () => {
  it('декодирует иконку 64×64 в RGBA', async () => {
    const image = decodePng(await readFile(ICON_PATH))

    expect(image.width).toBe(64)
    expect(image.height).toBe(64)
    expect(image.pixels.length).toBe(64 * 64 * 4)
  })

  it('сохраняет прозрачность углов и непрозрачный центр', async () => {
    const image = decodePng(await readFile(ICON_PATH))
    const [, , , cornerAlpha] = image.pixels
    const centerAlpha = image.pixels[(32 * 64 + 32) * 4 + 3]

    expect(cornerAlpha).toBe(0)
    expect(centerAlpha).toBe(255)
  })

  it('бросает ошибку на посторонних данных', () => {
    expect(() => decodePng(new Uint8Array([1, 2, 3, 4]))).toThrow()
  })
})

describe('flattenOnColor', () => {
  it('заменяет прозрачные пиксели цветом фона', async () => {
    const image = decodePng(await readFile(ICON_PATH))
    const flat = flattenOnColor(image, { r: 0x12, g: 0x10, b: 0x17 })

    expect(Array.from(flat.subarray(0, 3))).toEqual([0x12, 0x10, 0x17])
    expect(flat.length).toBe(64 * 64 * 3)
  })
})

describe('encodeBmp32', () => {
  it('пишет BMP 32 бит с прямым порядком строк снизу вверх', () => {
    const rgb = new Uint8Array([10, 20, 30, 40, 50, 60])
    const bmp = encodeBmp32(2, 1, rgb)

    expect(String.fromCharCode(bmp[0], bmp[1])).toBe('BM')
    expect(bmp.length).toBe(54 + 2 * 4)
    expect(bmp[28]).toBe(32)
    expect(Array.from(bmp.subarray(54, 58))).toEqual([30, 20, 10, 0])
    expect(Array.from(bmp.subarray(58, 62))).toEqual([60, 50, 40, 0])
  })
})
