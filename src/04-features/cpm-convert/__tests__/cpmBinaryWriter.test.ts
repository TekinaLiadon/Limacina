import { describe, expect, it } from 'vitest'
import { CpmBinaryWriter, DIV, HEADER, bytesToBase64 } from '../cpmBinaryWriter'

const write = (fn: (w: CpmBinaryWriter) => void): number[] => {
  const w = new CpmBinaryWriter()
  fn(w)
  return [...w.toArray()]
}

describe('cpmBinaryWriter', () => {
  it('keeps the format constants from the mod sources', () => {
    expect(HEADER).toBe(0x53)
    expect(DIV).toBe(682)
  })

  it('masks writeByte to a single byte', () => {
    expect(write((w) => w.writeByte(0x53))).toEqual([83])
    expect(write((w) => w.writeByte(256))).toEqual([0])
  })

  it('writes shorts big-endian like DataOutputStream', () => {
    expect(write((w) => w.writeShort(0x1234))).toEqual([18, 52])
    expect(write((w) => w.writeShort(0x53))).toEqual([0, 83])
    expect(write((w) => w.writeShort(-682))).toEqual([253, 86])
  })

  it('copies writeBytes input as is', () => {
    expect(write((w) => w.writeBytes([1, 2, 3]))).toEqual([1, 2, 3])
    expect(write((w) => w.writeBytes(new Uint8Array([4, 5])))).toEqual([4, 5])
  })

  it('writes megabyte payloads byte-exactly across buffer regrowths', () => {
    const reference = new Uint8Array(2 * 1024 * 1024)
    for (let i = 0; i < reference.length; i += 1) reference[i] = (i * 131 + 17) % 251
    const writer = new CpmBinaryWriter()
    const chunkSize = 0x8000
    for (let offset = 0; offset < reference.length; offset += chunkSize) {
      writer.writeBytes(reference.subarray(offset, offset + chunkSize))
    }
    for (let i = 0; i < 4096; i += 1) writer.writeByte(reference[i] ?? 0)
    writer.writeBytes(reference.subarray(reference.length - 10))

    const written = writer.toArray()
    expect(written.length).toBe(reference.length + 4096 + 10)
    let mismatch: string | null = null
    for (let i = 0; i < reference.length && mismatch === null; i += 1) {
      if (written[i] !== reference[i]) mismatch = `байт ${i}: ${written[i]} !== ${reference[i]}`
    }
    expect(mismatch).toBeNull()
    for (let i = 0; i < 4096; i += 1) {
      expect(written[reference.length + i]).toBe(reference[i])
    }
  })

  it('writes unsigned LEB128 varints like IOHelper.writeVarInt', () => {
    expect(write((w) => w.writeVarInt(0))).toEqual([0])
    expect(write((w) => w.writeVarInt(127))).toEqual([127])
    expect(write((w) => w.writeVarInt(128))).toEqual([128, 1])
    expect(write((w) => w.writeVarInt(300))).toEqual([172, 2])
    expect(write((w) => w.writeVarInt(16384))).toEqual([128, 128, 1])
    expect(write((w) => w.writeVarInt(2147483647))).toEqual([255, 255, 255, 255, 7])
  })

  it('scales floats by DIV with rounding', () => {
    expect(write((w) => w.writeFloat2(0))).toEqual([0, 0])
    expect(write((w) => w.writeFloat2(1))).toEqual([2, 170])
    expect(write((w) => w.writeFloat2(-1))).toEqual([253, 86])
    expect(write((w) => w.writeFloat2(0.25))).toEqual([0, 171])
    expect(write((w) => w.writeFloat2(48))).toEqual([127, 224])
  })

  it('rejects floats outside the short vector range', () => {
    expect(() => write((w) => w.writeFloat2(48.05))).toThrow(/не помещается/)
    expect(() => write((w) => w.writeFloat2(-48.1))).toThrow(/не помещается/)
  })

  it('writes vec6b as three scaled shorts', () => {
    expect(write((w) => w.writeVec6b({ x: 1, y: 0, z: -1 }))).toEqual([2, 170, 0, 0, 253, 86])
  })

  it('normalizes angles into 0-360 and scales them to shorts', () => {
    expect(write((w) => w.writeAngle({ x: 0, y: 0, z: 0 }))).toEqual([0, 0, 0, 0, 0, 0])
    expect(write((w) => w.writeAngle({ x: 90, y: 0, z: 0 }))).toEqual([64, 0, 0, 0, 0, 0])
    expect(write((w) => w.writeAngle({ x: -90, y: 450, z: 360 }))).toEqual([191, 255, 64, 0, 0, 0])
    expect(write((w) => w.writeAngle({ x: 7.5, y: 0, z: 0 }))).toEqual([5, 85, 0, 0, 0, 0])
  })

  it('writes object blocks as enum, varint length and payload', () => {
    expect(
      write((w) => w.writeObjectBlock(12, () => {})),
    ).toEqual([12, 0])
    expect(
      write((w) =>
        w.writeObjectBlock(3, (inner) => {
          inner.writeByte(1)
          inner.writeByte(2)
          inner.writeByte(3)
        }),
      ),
    ).toEqual([3, 3, 1, 2, 3])
    const bytes = write((w) =>
      w.writeObjectBlock(8, (inner) => {
        for (let i = 0; i < 200; i++) inner.writeByte(7)
      }),
    )
    expect(bytes.slice(0, 3)).toEqual([8, 200, 1])
    expect(bytes).toHaveLength(203)
  })

  it('writes UTF strings with a varint length prefix and standard UTF-8 like IOHelper.writeUTF', () => {
    expect(write((w) => w.writeUTF(''))).toEqual([0])
    expect(write((w) => w.writeUTF('Wave'))).toEqual([4, 87, 97, 118, 101])
    expect(write((w) => w.writeUTF('Привет'))).toEqual([12, 208, 159, 209, 128, 208, 184, 208, 178, 208, 181, 209, 130])
    expect(write((w) => w.writeUTF('a\u0000b'))).toEqual([3, 97, 0, 98])
    expect(write((w) => w.writeUTF('€'))).toEqual([3, 226, 130, 172])
    expect(write((w) => w.writeUTF('😀'))).toEqual([4, 240, 159, 152, 128])
  })

  it('writes long UTF strings with a multibyte varint length', () => {
    const value = 'a'.repeat(200)
    const bytes = write((w) => w.writeUTF(value))
    expect(bytes.slice(0, 2)).toEqual([200, 1])
    expect(bytes).toHaveLength(202)
  })

  it('encodes base64 from raw bytes', () => {
    expect(bytesToBase64(new Uint8Array([83, 0, 255]))).toBe('UwD/')
    expect(bytesToBase64(new Uint8Array([1, 2, 3, 4]))).toBe('AQIDBA==')
    expect(bytesToBase64(new Uint8Array([]))).toBe('')
  })

  it('encodes payloads spanning several chunks without corruption', () => {
    for (const length of [8191, 8192, 8193, 20000]) {
      const bytes = new Uint8Array(length)
      for (let i = 0; i < length; i += 1) bytes[i] = (i * 31 + 7) % 251
      let reference = ''
      for (const byte of bytes) reference += String.fromCharCode(byte)
      expect(bytesToBase64(bytes)).toBe(btoa(reference))
    }
  })
})
