import { watch, type Ref } from 'vue'
import * as THREE from 'three'
import { setFaceQuad, uvAttributeOf, type ViewerControls } from '@/06-shared'
import { useViewerModel } from '@/04-features/viewer/useViewerModel'
import { fitToView } from '@/04-features/viewer/useViewerCamera'

interface BodyPart {
  w: number
  h: number
  d: number
  pos: [number, number, number]
  faces: [number, number][]
  overlayDelta: [number, number]
  inflate: number
}

function createParts(slim: boolean): BodyPart[] {
  const armW = slim ? 3 : 4
  const armX = slim ? 5.5 : 6
  const rightArmFaces: [number, number][] = slim
    ? [[47, 20], [40, 20], [44, 16], [47, 16], [44, 20], [51, 20]]
    : [[48, 20], [40, 20], [44, 16], [48, 16], [44, 20], [52, 20]]
  const leftArmFaces: [number, number][] = slim
    ? [[39, 52], [32, 52], [36, 48], [39, 48], [36, 52], [43, 52]]
    : [[40, 52], [32, 52], [36, 48], [40, 48], [36, 52], [44, 52]]

  return [
    {
      w: 8, h: 8, d: 8, pos: [0, 10, 0],
      faces: [[16, 8], [0, 8], [8, 0], [16, 0], [8, 8], [24, 8]],
      overlayDelta: [32, 0], inflate: 0.5,
    },
    {
      w: 8, h: 12, d: 4, pos: [0, 0, 0],
      faces: [[28, 20], [16, 20], [20, 16], [28, 16], [20, 20], [32, 20]],
      overlayDelta: [0, 16], inflate: 0.25,
    },
    {
      w: armW, h: 12, d: 4, pos: [-armX, 0, 0],
      faces: rightArmFaces,
      overlayDelta: [0, 16], inflate: 0.25,
    },
    {
      w: armW, h: 12, d: 4, pos: [armX, 0, 0],
      faces: leftArmFaces,
      overlayDelta: [16, 0], inflate: 0.25,
    },
    {
      w: 4, h: 12, d: 4, pos: [-2, -12, 0],
      faces: [[8, 20], [0, 20], [4, 16], [8, 16], [4, 20], [12, 20]],
      overlayDelta: [0, 16], inflate: 0.25,
    },
    {
      w: 4, h: 12, d: 4, pos: [2, -12, 0],
      faces: [[24, 52], [16, 52], [20, 48], [24, 48], [20, 52], [28, 52]],
      overlayDelta: [-16, 0], inflate: 0.25,
    },
  ]
}

interface AddMeshParams {
  part: BodyPart
  mirrorFrom: BodyPart | null
  uvShift: [number, number]
  inflate: number
  material: THREE.Material
}

function buildPlayerModel(texture: THREE.Texture, slim: boolean): THREE.Group {
  const group = new THREE.Group()
  const img = texture.image
  if (!(img instanceof HTMLImageElement)) return group
  const texW = img.width
  const texH = img.height
  const s = texW / 64
  const isOldFormat = texH === 32 * s
  const parts = createParts(slim)

  const addMesh = ({
    part,
    mirrorFrom,
    uvShift,
    inflate,
    material,
  }: AddMeshParams): void => {
    const geo = new THREE.BoxGeometry(
      part.w + inflate * 2,
      part.h + inflate * 2,
      part.d + inflate * 2,
    )
    const uvAttr = uvAttributeOf(geo)

    const faceDims: [number, number][] = [
      [part.d, part.h],
      [part.d, part.h],
      [part.w, part.d],
      [part.w, part.d],
      [part.w, part.h],
      [part.w, part.h],
    ]

    const flipU = mirrorFrom !== null

    for (let i = 0; i < 6; i++) {
      const source = mirrorFrom ?? part
      const faceSlot = flipU && i === 0 ? 1 : flipU && i === 1 ? 0 : i
      const face = source.faces[faceSlot]
      if (face === undefined) continue
      const u = face[0] + uvShift[0]
      const v = face[1] + uvShift[1]
      const [fw = 0, fh = 0] = faceDims[i] ?? []

      const u0 = (u * s) / texW
      const v0 = 1 - (v * s) / texH
      const u1 = (u * s + fw * s) / texW
      const v1 = 1 - (v * s + fh * s) / texH

      const base = i * 4
      const uLeft = flipU ? u1 : u0
      const uRight = flipU ? u0 : u1

      const quad: [number, number][] = i === 2 || i === 3
        ? [[uLeft, v1], [uRight, v1], [uLeft, v0], [uRight, v0]]
        : [[uLeft, v0], [uRight, v0], [uLeft, v1], [uRight, v1]]
      setFaceQuad(uvAttr, base, quad)
    }
    uvAttr.needsUpdate = true

    const mesh = new THREE.Mesh(geo, material)
    mesh.position.set(...part.pos)
    group.add(mesh)
  }

  const baseMat = new THREE.MeshLambertMaterial({ map: texture })
  const overlayMat = new THREE.MeshLambertMaterial({
    map: texture,
    transparent: true,
    alphaTest: 0.01,
    side: THREE.DoubleSide,
  })

  parts.forEach((part, index) => {
    const mirrorFrom = isOldFormat && index === 3
      ? parts[2] ?? null
      : isOldFormat && index === 5
        ? parts[4] ?? null
        : null
    addMesh({ part, mirrorFrom, uvShift: [0, 0], inflate: 0, material: baseMat })
    if (!isOldFormat || index === 0) {
      addMesh({ part, mirrorFrom: null, uvShift: part.overlayDelta, inflate: part.inflate, material: overlayMat })
    }
  })

  group.scale.set(0.4, 0.4, 0.4)
  group.position.y = 0
  return group
}

export interface SkinViewerOptions {
  onTextureError?: (url: string) => void
  background?: number | string | undefined
}

interface UseSkinViewerParams {
  container: Ref<HTMLDivElement | null>
  skinUrl: Ref<string>
  controls: ViewerControls
  slim: Ref<boolean>
  options?: SkinViewerOptions | undefined
}

export function useSkinViewer({
  container,
  skinUrl,
  controls,
  slim,
  options = {},
}: UseSkinViewerParams) {
  const { rebuildModel, loadModel, clearModel } = useViewerModel(
    container,
    controls,
    {
      build: (texture: THREE.Texture): THREE.Group => buildPlayerModel(texture, slim.value),
      onModelShown: (_group, _texture, api): void => {
        fitToView(api)
      },
      onTextureError: (url: string): void => {
        options.onTextureError?.(url)
      },
      background: options.background,
    },
  )

  watch(skinUrl, (url: string) => {
    if (url) loadModel(url)
    else clearModel()
  }, { immediate: true })

  watch(slim, () => {
    rebuildModel()
  })

  return {}
}
