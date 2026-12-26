import { convertBbmodelAnimations, isLegacyBbmodel, type BbmodelAnimatorTarget } from './bbmodelAnimations'
import { PLAYER_PART_ORDINALS, ROOT_PIVOTS } from '@/04-features/cpm-viewer/playerParts'
import { decodePngDataUrl, isRecord, nameOf, parseJsonRecord, requireNumber, requireVec3 } from '@/06-shared'
import type { CPMAnimation, CPMChild, CPMConfig, CPMElement, CPMFaceUV, CPMVec3 } from '@/05-entities'

export interface BbmodelParseResult {
  config: CPMConfig
  skinPng: Uint8Array | null
  animations: CPMAnimation[]
}

const VANILLA_PART_IDS = ['head', 'body', 'left_arm', 'right_arm', 'left_leg', 'right_leg']
const FACE_TO_CPM: Record<string, string> = {
  north: 'south',
  south: 'north',
  east: 'east',
  west: 'west',
  up: 'up',
  down: 'down',
}
const UPSIDE_DOWN_FACES = new Set(['up', 'down'])
const ROT_BY_DEG: Record<number, string> = { 0: '0', 90: '90', 180: '180', 270: '270' }

const NO_ELEMENTS_MESSAGE = 'Файл .bbmodel не содержит поддерживаемых элементов модели'
const FIRST_STORE_ID = 100

const ZERO: CPMVec3 = { x: 0, y: 0, z: 0 }
const ONE: CPMVec3 = { x: 1, y: 1, z: 1 }

type CubeNode = Record<string, unknown>

interface BbmodelParserState {
  byUuid: Map<string, CubeNode>
  groupsByUuid: Map<string, CubeNode>
  animators: Map<string, BbmodelAnimatorTarget>
  nextStoreId: number
}

function registerAnimator(state: BbmodelParserState, uuid: unknown, id: number, hidden: boolean): void {
  if (typeof uuid !== 'string') return
  state.animators.set(uuid, { id, hidden })
}

function groupDataOf(node: CubeNode, state: BbmodelParserState): CubeNode {
  if (state.groupsByUuid.size === 0 || typeof node.uuid !== 'string') return node
  return state.groupsByUuid.get(node.uuid) ?? node
}

function rotationAxesOf(value: unknown, label: string): CPMVec3 {
  if (!Array.isArray(value) || value.length < 3) return { ...ZERO }
  const [x, y, z] = value
  return {
    x: requireNumber(x ?? 0, label),
    y: requireNumber(y ?? 0, label),
    z: requireNumber(z ?? 0, label),
  }
}

function rotationOf(value: unknown): CPMVec3 {
  const axes = rotationAxesOf(value, 'rotation')
  if (axes.x === 0 && axes.y === 0 && axes.z === 0) return { ...ZERO }
  return { x: axes.x + 0, y: -axes.y + 0, z: -axes.z + 0 }
}

function isRotated(value: unknown): boolean {
  const axes = rotationAxesOf(value, 'rotation')
  return axes.x !== 0 || axes.y !== 0 || axes.z !== 0
}

function matchVanillaPart(groupName: string): string | null {
  const normalized = groupName.trim().toLowerCase()
  let best: string | null = null
  for (const partId of VANILLA_PART_IDS) {
    if (normalized.startsWith(partId) && (best === null || partId.length > best.length)) {
      best = partId
    }
  }
  return best
}

function customRootId(name: string): string {
  return matchVanillaPart(name) === null ? name : `${name}_custom`
}

function extractSkinPng(textures: unknown): Uint8Array | null {
  if (!Array.isArray(textures)) return null
  for (const texture of textures) {
    if (!isRecord(texture) || typeof texture.source !== 'string' || texture.source === '') continue
    return decodePngDataUrl(texture.source, nameOf(texture, 'texture'))
  }
  return null
}

function faceUVOf(cube: CubeNode): Record<string, CPMFaceUV> | undefined {
  const { faces } = cube
  if (!isRecord(faces)) return undefined
  const cubeName = nameOf(cube, 'cube')
  const faceUV: Record<string, CPMFaceUV> = {}
  for (const [bbFace, cpmFace] of Object.entries(FACE_TO_CPM)) {
    const face = faces[bbFace]
    if (!isRecord(face) || face.texture === null || !Array.isArray(face.uv) || face.uv.length < 4) continue
    const [sx, sy, ex, ey] = face.uv
    const label = `UV грани ${bbFace} куба "${cubeName}"`
    const bbRotation = typeof face.rotation === 'number' ? face.rotation : 0
    const degrees = (Math.round(bbRotation) + (UPSIDE_DOWN_FACES.has(cpmFace) ? 180 : 0) + 360) % 360
    const rot = ROT_BY_DEG[degrees]
    if (rot === undefined) {
      throw new Error(`Поворот грани ${bbFace} куба "${cubeName}" должен быть 0, 90, 180 или 270`)
    }
    faceUV[cpmFace] = {
      sx: requireNumber(sx, label),
      sy: requireNumber(sy, label),
      ex: requireNumber(ex, label),
      ey: requireNumber(ey, label),
      rot,
      autoUV: false,
    }
  }
  return Object.keys(faceUV).length > 0 ? faceUV : undefined
}

function applyUv(cube: CubeNode, child: CPMChild): void {
  if (cube.box_uv === true && Array.isArray(cube.uv_offset)) {
    const [u, v] = cube.uv_offset
    child.u = Math.round(requireNumber(u, 'uv_offset куба'))
    child.v = Math.round(requireNumber(v, 'uv_offset куба'))
    child.textureSize = 1
    return
  }
  const faceUV = faceUVOf(cube)
  if (faceUV) child.faceUV = faceUV
}

function parseCube(cube: CubeNode, refOrigin: CPMVec3, state: BbmodelParserState): CPMChild {
  const name = nameOf(cube, 'cube')
  const from = requireVec3(cube.from, `from куба "${name}"`)
  const to = requireVec3(cube.to, `to куба "${name}"`)
  const inflate = typeof cube.inflate === 'number' && Number.isFinite(cube.inflate) ? cube.inflate : 0
  const rotated = isRotated(cube.rotation)
  const origin = rotated ? requireVec3(cube.origin, `origin куба "${name}"`) : refOrigin
  const child: CPMChild = {
    name,
    size: {
      x: to.x - from.x + inflate * 2,
      y: to.y - from.y + inflate * 2,
      z: to.z - from.z + inflate * 2,
    },
    pos: rotated
      ? { x: origin.x - refOrigin.x, y: refOrigin.y - origin.y, z: refOrigin.z - origin.z }
      : { ...ZERO },
    offset: {
      x: from.x - inflate - origin.x,
      y: origin.y - (to.y + inflate),
      z: origin.z - (to.z + inflate),
    },
    rotation: rotationOf(cube.rotation),
    scale: { ...ONE },
  }
  if (cube.visibility === false) child.hidden = true
  child.storeID = state.nextStoreId++
  registerAnimator(state, cube.uuid, child.storeID, child.hidden === true)
  applyUv(cube, child)
  return child
}

function childrenOf(nodes: unknown, state: BbmodelParserState, parentOrigin: CPMVec3): CPMChild[] {
  if (!Array.isArray(nodes)) return []
  const children: CPMChild[] = []
  for (const node of nodes) {
    if (typeof node === 'string') {
      const cube = state.byUuid.get(node)
      if (cube) children.push(parseCube(cube, parentOrigin, state))
      continue
    }
    if (isRecord(node) && Array.isArray(node.children)) {
      children.push(parseGroup(node, state, parentOrigin))
    }
  }
  return children
}

function parseGroup(node: CubeNode, state: BbmodelParserState, parentOrigin: CPMVec3): CPMChild {
  const data = groupDataOf(node, state)
  const name = nameOf(data, 'group')
  const origin = requireVec3(data.origin, `origin группы "${name}"`)
  const storeId = state.nextStoreId++
  const child: CPMChild = {
    name,
    size: { ...ZERO },
    offset: { ...ZERO },
    pos: {
      x: origin.x - parentOrigin.x,
      y: parentOrigin.y - origin.y,
      z: parentOrigin.z - origin.z,
    },
    rotation: rotationOf(data.rotation),
    scale: { ...ONE },
    storeID: storeId,
    children: childrenOf(node.children, state, origin),
  }
  registerAnimator(state, node.uuid, storeId, false)
  return child
}

function parseRootGroup(
  node: CubeNode,
  state: BbmodelParserState,
  claimedParts: Set<string>,
): CPMElement | null {
  const data = groupDataOf(node, state)
  const name = nameOf(data, 'group')
  const origin = requireVec3(data.origin, `origin группы "${name}"`)
  const children = childrenOf(node.children, state, origin)
  if (children.length === 0) return null

  const partId = matchVanillaPart(name)
  if (partId !== null && !claimedParts.has(partId)) {
    claimedParts.add(partId)
    const pivot = ROOT_PIVOTS[partId] ?? ZERO
    const ordinal = PLAYER_PART_ORDINALS[partId] ?? 0
    registerAnimator(state, node.uuid, ordinal, false)
    return {
      id: partId,
      name,
      pos: {
        x: origin.x - pivot.x,
        y: pivot.y - origin.y,
        z: pivot.z - origin.z,
      },
      rotation: rotationOf(data.rotation),
      children,
    }
  }
  const storeId = state.nextStoreId++
  registerAnimator(state, node.uuid, storeId, false)
  return {
    id: customRootId(name),
    name,
    customPart: true,
    pos: { x: origin.x, y: -origin.y, z: -origin.z },
    rotation: rotationOf(data.rotation),
    storeID: storeId,
    children,
  }
}

function parseLooseCubeRoot(cube: CubeNode, state: BbmodelParserState): CPMElement {
  const name = nameOf(cube, 'cube')
  const origin = requireVec3(cube.origin, `origin куба "${name}"`)
  return {
    id: customRootId(name),
    name,
    customPart: true,
    pos: { x: origin.x, y: -origin.y, z: -origin.z },
    rotation: { ...ZERO },
    children: [parseCube(cube, origin, state)],
  }
}

export function parseBbmodel(data: Uint8Array): BbmodelParseResult {
  const parsed = parseJsonRecord(data)

  const { elements } = parsed
  if (!Array.isArray(elements)) throw new Error(NO_ELEMENTS_MESSAGE)

  const rejected: string[] = []
  const byUuid = new Map<string, CubeNode>()
  for (const element of elements) {
    if (!isRecord(element)) continue
    if (element.type !== undefined && element.type !== 'cube') {
      rejected.push(nameOf(element, 'без имени'))
      continue
    }
    const { uuid } = element
    if (typeof uuid === 'string') byUuid.set(uuid, element)
  }
  if (rejected.length > 0) {
    throw new Error(`Конвертер поддерживает только кубы, в модели найдены другие элементы: ${rejected.join(', ')}`)
  }

  const { outliner } = parsed
  if (!Array.isArray(outliner) || byUuid.size === 0) throw new Error(NO_ELEMENTS_MESSAGE)

  const groupsByUuid = new Map<string, CubeNode>()
  if (Array.isArray(parsed.groups)) {
    for (const group of parsed.groups) {
      if (isRecord(group) && typeof group.uuid === 'string') groupsByUuid.set(group.uuid, group)
    }
  }
  const state: BbmodelParserState = {
    byUuid,
    groupsByUuid,
    animators: new Map(),
    nextStoreId: FIRST_STORE_ID,
  }

  const skinPng = extractSkinPng(parsed.textures)
  const { resolution } = parsed
  const width = requireNumber(isRecord(resolution) ? resolution.width : undefined, 'resolution.width')
  const height = requireNumber(isRecord(resolution) ? resolution.height : undefined, 'resolution.height')

  const claimedParts = new Set<string>()
  const roots: CPMElement[] = []
  for (const node of outliner) {
    if (typeof node === 'string') {
      const cube = byUuid.get(node)
      if (cube) roots.push(parseLooseCubeRoot(cube, state))
      continue
    }
    if (!isRecord(node) || !Array.isArray(node.children)) continue
    const root = parseRootGroup(node, state, claimedParts)
    if (root) roots.push(root)
  }
  if (roots.length === 0) throw new Error(NO_ELEMENTS_MESSAGE)

  const animations = convertBbmodelAnimations(parsed.animations, state.animators, isLegacyBbmodel(parsed.meta))

  return {
    config: {
      skinSize: { x: width, y: height },
      elements: roots,
    },
    skinPng,
    animations,
  }
}
