import { CpmBinaryWriter, HEADER, bytesToBase64 } from './cpmBinaryWriter'
import { ANIMATION_DATA_PART, writeAnimationParts, type CpmAnimationElementIndex } from './cpmAnimationWriter'
import { readCpmProjectZip } from './cpmProjectZip'
import { CUSTOM_PART_ORDINAL, PLAYER_PART_ORDINALS } from '@/04-features/cpm-viewer/playerParts'
import { DEFAULT_RGB, parseHexColor, readPngSize } from '@/06-shared'
import type { CPMAnimEnc, CPMAnimation, CPMChild, CPMConfig, CPMElement, CPMFaceUV } from '@/05-entities'

const PT = {
  END: 0, PLAYER: 1, DEFINITION: 3, SKIN: 5, PLAYER_PARTPOS: 7,
  RENDER_EFFECT: 8, SKIN_TYPE: 11, MODEL_ROOT: 12, DUP_ROOT: 14,
}

const RE = {
  GLOW: 0, SCALE: 1, HIDE: 2, COLOR: 3, SINGLE_TEX: 4,
  PER_FACE_UV: 5, UV_OVERFLOW: 6, HIDE_SKULL: 8, REMOVE_ARMOR_OFFSET: 9,
  EXTRUDE: 10, SCALING: 13, DISABLE_VANILLA: 16, REMOVE_BED_OFFSET: 17, INVIS_GLOW: 18,
}

const ROOT_MODEL_TYPE: Record<string, number> = {
  cape: 0, elytra_left: 1, elytra_right: 2,
  armor_helmet: 3, armor_body: 4, armor_left_arm: 5, armor_right_arm: 6,
  armor_leggings_body: 7, armor_left_leg: 8, armor_right_leg: 9,
  armor_left_foot: 10, armor_right_foot: 11,
}

const ROT_ORDINAL: Record<string, number> = { '0': 0, '90': 1, '180': 2, '270': 3 }
const FACE_ORDER = ['up', 'down', 'north', 'south', 'east', 'west']

interface V1Cube {
  name: string
  size: { x: number; y: number; z: number }
  pos: { x: number; y: number; z: number }
  offset: { x: number; y: number; z: number }
  rotation: { x: number; y: number; z: number }
  parentId: number
  id: number
  texSize: number
  u: number
  v: number
  rgb: number
}

const TEX_SIZE_EPSILON = 1e-6

function texSizeOf(child: CPMChild): number {
  if (child.texture === false) return 0
  const raw = child.textureSize ?? 1
  const value = child.mirror ? -Math.abs(raw) : raw
  const rounded = Math.round(value)
  if (Math.abs(value - rounded) > TEX_SIZE_EPSILON) {
    throw new Error(`texSize куба "${child.name}" должен быть целым числом, получено ${value}`)
  }
  if (rounded < -128 || rounded > 127) {
    throw new Error(`texSize куба "${child.name}" = ${rounded} не помещается в байт`)
  }
  return rounded
}

function writeVec3ub(w: CpmBinaryWriter, v: { x: number; y: number; z: number }, name: string): void {
  const toByte = (val: number): number => {
    const scaled = Math.round(val * 10)
    if (!(scaled >= 0 && scaled <= 255)) {
      throw new Error(`Размер куба "${name}" = ${val} не помещается в байт`)
    }
    return scaled
  }
  w.writeByte(toByte(v.x))
  w.writeByte(toByte(v.y))
  w.writeByte(toByte(v.z))
}

function writeCubeV1(w: CpmBinaryWriter, cube: V1Cube): void {
  writeVec3ub(w, cube.size, cube.name)
  w.writeVec6b(cube.pos)
  w.writeVec6b(cube.offset)
  w.writeAngle(cube.rotation)
  w.writeVarInt(cube.parentId)
  w.writeByte(cube.texSize)
  if (cube.texSize === 0) {
    w.writeByte((cube.rgb >>> 16) & 0xFF)
    w.writeByte((cube.rgb >>> 8) & 0xFF)
    w.writeByte(cube.rgb & 0xFF)
  } else {
    w.writeByte(cube.u & 0xFF)
    w.writeByte(cube.v & 0xFF)
  }
}

function writeFaceUVs(w: CpmBinaryWriter, faceUV: Record<string, CPMFaceUV>): void {
  let bits = 0
  FACE_ORDER.forEach((dir, i) => {
    if (faceUV[dir]) bits |= 1 << i
  })
  w.writeByte(bits)
  FACE_ORDER.forEach((dir) => {
    const f = faceUV[dir]
    if (!f) return
    w.writeVarInt(Math.round(f.sx))
    w.writeVarInt(Math.round(f.sy))
    w.writeVarInt(Math.round(f.ex))
    w.writeVarInt(Math.round(f.ey))
    w.writeEnum(ROT_ORDINAL[f.rot] ?? 0)
  })
}

function epsilonVec(v: { x: number; y: number; z: number } | undefined, eps: number): boolean {
  if (!v) return true
  return Math.abs(v.x) < eps && Math.abs(v.y) < eps && Math.abs(v.z) < eps
}

function vecNear(v: { x: number; y: number; z: number } | undefined, base: number, eps: number): boolean {
  if (!v) return base === 1
  return Math.abs(v.x - base) < eps && Math.abs(v.y - base) < eps && Math.abs(v.z - base) < eps
}

interface FlatModel {
  cubes: V1Cube[]
  elementIds: Map<CPMElement | CPMChild, number>
  animationElements: CpmAnimationElementIndex
}

function flatten(config: CPMConfig): FlatModel {
  const cubes: V1Cube[] = []
  const elementIds = new Map<CPMElement | CPMChild, number>()
  const animationElements: CpmAnimationElementIndex = new Map()
  let nextId = 10

  const pushAnimationEntry = (el: CPMElement, key: number | undefined, id: number): void => {
    if (key === undefined) return
    animationElements.set(key, {
      id,
      pos: el.pos ?? { x: 0, y: 0, z: 0 },
      rotation: el.rotation ?? { x: 0, y: 0, z: 0 },
      hidden: el.show === false,
      texture: true,
      recolor: false,
      rgb: 0,
    })
  }

  const pushPivotCube = (root: CPMElement, parentId: number): number => {
    const fakeId = nextId++
    elementIds.set(root, fakeId)
    pushAnimationEntry(root, root.storeID, fakeId)
    cubes.push({
      name: root.name,
      size: { x: 0, y: 0, z: 0 },
      pos: root.pos ?? { x: 0, y: 0, z: 0 },
      offset: { x: 0, y: 0, z: 0 },
      rotation: root.rotation ?? { x: 0, y: 0, z: 0 },
      parentId,
      id: fakeId,
      texSize: 0,
      u: 0,
      v: 0,
      rgb: 0,
    })
    return fakeId
  }

  const walk = (elements: (CPMElement | CPMChild)[], parentId: number): void => {
    for (const el of elements) {
      if ('id' in el) {
        const root = el
        if (root.customPart === true || root.dup === true) {
          const fakeId = pushPivotCube(root, CUSTOM_PART_ORDINAL)
          walk(root.children ?? [], fakeId)
          continue
        }
        const ordinal = PLAYER_PART_ORDINALS[root.id]
        if (ordinal === undefined) {
          const fakeId = pushPivotCube(root, CUSTOM_PART_ORDINAL)
          walk(root.children ?? [], fakeId)
          continue
        }
        elementIds.set(root, ordinal)
        pushAnimationEntry(root, ordinal, ordinal)
        walk(root.children ?? [], ordinal)
        continue
      }
      const child = el
      const id = nextId++
      elementIds.set(child, id)
      if (typeof child.storeID === 'number') {
        animationElements.set(child.storeID, {
          id,
          pos: child.pos ?? { x: 0, y: 0, z: 0 },
          rotation: child.rotation ?? { x: 0, y: 0, z: 0 },
          hidden: child.hidden === true,
          texture: child.texture !== false,
          recolor: child.recolor === true,
          rgb: parseHexColor(child.color) ?? DEFAULT_RGB,
        })
      }
      cubes.push({
        name: child.name,
        size: child.size ?? { x: 0, y: 0, z: 0 },
        pos: child.pos ?? { x: 0, y: 0, z: 0 },
        offset: child.offset ?? { x: 0, y: 0, z: 0 },
        rotation: child.rotation ?? { x: 0, y: 0, z: 0 },
        parentId,
        id,
        texSize: texSizeOf(child),
        u: child.u ?? 0,
        v: child.v ?? 0,
        rgb: parseHexColor(child.color) ?? DEFAULT_RGB,
      })
      walk(child.children ?? [], id)
    }
  }

  walk(config.elements ?? [], 0)
  return { cubes, elementIds, animationElements }
}

export interface CpmAnimationSource {
  animations?: CPMAnimation[]
  animEnc?: CPMAnimEnc | null
}

function writeAnimationBlock(def: CpmBinaryWriter, source: CpmAnimationSource | undefined, elements: CpmAnimationElementIndex): void {
  if (source === undefined) return
  const animations = source.animations ?? []
  if (animations.length === 0) return

  const parts = writeAnimationParts({ animations, animEnc: source.animEnc ?? null, elements })
  parts.forEach((part) => def.writeObjectBlock(ANIMATION_DATA_PART, (w) => w.writeBytes(part)))
}

export async function cpmProjectToBytes(data: Uint8Array, source?: CpmAnimationSource): Promise<Uint8Array> {
  const { config, skinPng } = await readCpmProjectZip(data)
  return cpmConfigToBytes(config, skinPng, source)
}

export async function cpmProjectToLinkBase64(data: Uint8Array, source?: CpmAnimationSource): Promise<string> {
  const { config, skinPng } = await readCpmProjectZip(data)
  return bytesToBase64(cpmConfigToLinkBytes(config, skinPng, source))
}

function appendChecksum(raw: Uint8Array): Uint8Array {
  let checksum = 0
  for (let i = 1; i < raw.length; i++) checksum = (checksum + (raw[i] ?? 0)) & 0xFFFF
  const result = new Uint8Array(raw.length + 2)
  result.set(raw)
  result[raw.length] = (checksum >>> 8) & 0xFF
  result[raw.length + 1] = checksum & 0xFF
  return result
}

export function cpmConfigToBytes(config: CPMConfig, skinPng: Uint8Array | null = null, source?: CpmAnimationSource): Uint8Array {
  const definition = buildDefinitionBytes(config, skinPng, source)
  const w = new CpmBinaryWriter()
  w.writeByte(HEADER)
  w.writeObjectBlock(PT.SKIN_TYPE, (ww) => {
    ww.writeByte(config.skinType === 'slim' ? 0 : 1)
  })
  w.writeObjectBlock(PT.DEFINITION, (ww) => {
    ww.writeBytes(definition)
  })
  w.writeObjectBlock(PT.END, () => {})
  return appendChecksum(w.toArray())
}

export function cpmConfigToLinkBytes(config: CPMConfig, skinPng: Uint8Array | null = null, source?: CpmAnimationSource): Uint8Array {
  const w = new CpmBinaryWriter()
  w.writeByte(HEADER)
  w.writeBytes(buildDefinitionBytes(config, skinPng, source))
  return appendChecksum(w.toArray())
}

interface DefinitionEffects {
  def: CpmBinaryWriter
  elementIds: Map<CPMElement | CPMChild, number>
  renderEffect: (effect: number, writeFn: (writer: CpmBinaryWriter) => void) => void
  hideElement: (id: number) => void
}

function createDefinitionEffects(
  def: CpmBinaryWriter,
  elementIds: Map<CPMElement | CPMChild, number>,
): DefinitionEffects {
  const renderEffect = (effect: number, writeFn: (writer: CpmBinaryWriter) => void): void => {
    def.writeObjectBlock(PT.RENDER_EFFECT, (w) => {
      w.writeEnum(effect)
      writeFn(w)
    })
  }
  const hideElement = (id: number): void => {
    renderEffect(RE.HIDE, (w) => {
      w.writeVarInt(id)
    })
  }
  return { def, elementIds, renderEffect, hideElement }
}

function writeCubes(def: CpmBinaryWriter, cubes: V1Cube[]): void {
  def.writeVarInt(cubes.length)
  const sorted = [...cubes].sort((a, b) => a.id - b.id)
  for (const cube of sorted) {
    writeCubeV1(def, cube)
  }
}

function writePlayerPartsMask(def: CpmBinaryWriter, config: CPMConfig): void {
  const keepBits = new Array(8).fill(false)
  for (const el of config.elements ?? []) {
    if (el.customPart === true || el.dup === true) continue
    const idx = PLAYER_PART_ORDINALS[el.id]
    if (idx === undefined) continue
    keepBits[idx] = el.show !== false
  }
  def.writeObjectBlock(PT.PLAYER, (w) => {
    let v = 0
    keepBits.forEach((keep, i) => {
      if (keep) v |= 1 << i
    })
    w.writeByte(v)
  })
}

function writeSkin(def: CpmBinaryWriter, config: CPMConfig, skinPng: Uint8Array | null): void {
  if (!skinPng) return
  readPngSize(skinPng)
  def.writeObjectBlock(PT.SKIN, (w) => {
    w.writeShort(config.skinSize.x)
    w.writeShort(config.skinSize.y)
    w.writeVarInt(skinPng.length)
    w.writeBytes(skinPng)
  })
}

function writePlayerPartPositions(
  def: CpmBinaryWriter,
  config: CPMConfig,
  elementIds: Map<CPMElement | CPMChild, number>,
): void {
  for (const el of config.elements ?? []) {
    if (el.customPart === true || el.dup === true) continue
    if (PLAYER_PART_ORDINALS[el.id] === undefined) continue
    if (epsilonVec(el.pos, 0.1) && epsilonVec(el.rotation, 0.1)) continue
    const id = elementIds.get(el) ?? 0
    def.writeObjectBlock(PT.PLAYER_PARTPOS, (w) => {
      w.writeVarInt(id)
      w.writeVec6b(el.pos ?? { x: 0, y: 0, z: 0 })
      w.writeAngle(el.rotation ?? { x: 0, y: 0, z: 0 })
    })
  }
}

function writeChildEffects(ctx: DefinitionEffects, child: CPMChild): void {
  const id = ctx.elementIds.get(child) ?? 0
  const rgb = parseHexColor(child.color) ?? DEFAULT_RGB

  if (child.glow) {
    ctx.renderEffect(RE.GLOW, (w) => {
      w.writeVarInt(id)
    })
  }
  const meshScale = child.scale
  const mcScale = child.mcScale ?? 0
  if (Math.abs(mcScale) > 0.0001 || !vecNear(meshScale, 1, 0.001)) {
    ctx.renderEffect(RE.SCALE, (w) => {
      w.writeVarInt(id)
      w.writeFloat2(mcScale)
      w.writeVec6b(meshScale ?? { x: 1, y: 1, z: 1 })
    })
  }
  if (child.hidden === true) {
    ctx.hideElement(id)
  }
  if (child.recolor) {
    ctx.renderEffect(RE.COLOR, (w) => {
      w.writeVarInt(id)
      w.writeByte((rgb >>> 16) & 0xFF)
      w.writeByte((rgb >>> 8) & 0xFF)
      w.writeByte(rgb & 0xFF)
    })
  }
  if (child.singleTex) {
    ctx.renderEffect(RE.SINGLE_TEX, (w) => {
      w.writeVarInt(id)
    })
  }
  if (child.extrude) {
    ctx.renderEffect(RE.EXTRUDE, (w) => {
      w.writeVarInt(id)
    })
  }
  const { faceUV } = child
  if (faceUV && Object.keys(faceUV).length > 0) {
    ctx.renderEffect(RE.PER_FACE_UV, (w) => {
      w.writeVarInt(id)
      writeFaceUVs(w, faceUV)
    })
  }
  if ((child.u ?? 0) > 255 || (child.v ?? 0) > 255) {
    ctx.renderEffect(RE.UV_OVERFLOW, (w) => {
      w.writeVarInt(id)
      w.writeVarInt(child.u ?? 0)
      w.writeVarInt(child.v ?? 0)
    })
  }
}

function walkChildEffects(ctx: DefinitionEffects, elements: (CPMElement | CPMChild)[]): void {
  for (const el of elements) {
    if ('id' in el) {
      walkChildEffects(ctx, el.children ?? [])
      continue
    }
    writeChildEffects(ctx, el)
    walkChildEffects(ctx, el.children ?? [])
  }
}

function writeRoot(ctx: DefinitionEffects, el: CPMElement, id: number): void {
  if (el.dup === true) {
    if (el.show === false) ctx.hideElement(id)
    ctx.def.writeObjectBlock(PT.DUP_ROOT, (w) => {
      w.writeVarInt(id)
      w.writeEnum(PLAYER_PART_ORDINALS[el.id] ?? 0)
    })
  } else if (ROOT_MODEL_TYPE[el.id] !== undefined) {
    if (el.show === false) ctx.hideElement(id)
    ctx.def.writeObjectBlock(PT.MODEL_ROOT, (w) => {
      w.writeVarInt(id)
      w.writeEnum(ROOT_MODEL_TYPE[el.id] ?? 0)
    })
  } else if (el.customPart === true && el.show === false) {
    ctx.hideElement(id)
  }
  if (el.disableVanillaAnim === true) {
    ctx.renderEffect(RE.DISABLE_VANILLA, (w) => {
      w.writeVarInt(id)
    })
  }
}

function writeRoots(ctx: DefinitionEffects, config: CPMConfig): void {
  for (const el of config.elements ?? []) {
    writeRoot(ctx, el, ctx.elementIds.get(el) ?? 0)
  }
}

function writeConfigEffects(ctx: DefinitionEffects, config: CPMConfig): void {
  const scaling = config.scaling ?? 1
  if (scaling !== 0 && scaling !== 1) {
    ctx.renderEffect(RE.SCALING, (w) => {
      w.writeEnum(0)
      w.writeFloat2(scaling)
    })
  }
  if (config.hideHeadIfSkull !== true) {
    ctx.renderEffect(RE.HIDE_SKULL, (w) => {
      w.writeByte(0)
    })
  }
  if (config.removeArmorOffset === true) {
    ctx.renderEffect(RE.REMOVE_ARMOR_OFFSET, (w) => {
      w.writeByte(1)
    })
  }
  if (config.removeBedOffset === true) {
    ctx.renderEffect(RE.REMOVE_BED_OFFSET, () => {})
  }
  if (config.enableInvisGlow === true) {
    ctx.renderEffect(RE.INVIS_GLOW, () => {})
  }
}

function buildDefinitionBytes(config: CPMConfig, skinPng: Uint8Array | null, source?: CpmAnimationSource): Uint8Array {
  const { cubes, elementIds, animationElements } = flatten(config)
  const def = new CpmBinaryWriter()
  const ctx = createDefinitionEffects(def, elementIds)

  writeCubes(def, cubes)
  writePlayerPartsMask(def, config)
  writeSkin(def, config, skinPng)
  writePlayerPartPositions(def, config, elementIds)
  walkChildEffects(ctx, config.elements ?? [])
  writeRoots(ctx, config)
  writeAnimationBlock(def, source, animationElements)
  writeConfigEffects(ctx, config)
  def.writeObjectBlock(PT.END, () => {})
  return def.toArray()
}
