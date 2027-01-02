import { describe, expect, it } from 'vitest'
import * as THREE from 'three'
import { buildPlayerModel } from '../skinModelBuilder'

const makeTexture = (width: number, height: number): THREE.Texture => {
  const texture = new THREE.Texture()
  const image = document.createElement('img')
  Object.defineProperty(image, 'width', { value: width, configurable: true })
  Object.defineProperty(image, 'height', { value: height, configurable: true })
  texture.image = image
  return texture
}

const meshesOf = (group: THREE.Group): THREE.Mesh[] =>
  group.children.filter((child): child is THREE.Mesh => child instanceof THREE.Mesh)

const boxWidthOf = (mesh: THREE.Mesh): number =>
  (mesh.geometry as THREE.BoxGeometry).parameters.width

describe('buildPlayerModel', () => {
  it('builds base and overlay parts for a classic 64x64 skin', () => {
    const group = buildPlayerModel(makeTexture(64, 64), false)
    const meshes = meshesOf(group)

    expect(meshes).toHaveLength(12)
    expect(boxWidthOf(meshes[0]!)).toBe(8)
    expect(boxWidthOf(meshes[4]!)).toBe(4)
    expect(boxWidthOf(meshes[6]!)).toBe(4)
    expect(group.scale.x).toBe(0.4)
  })

  it('narrows the arms to three pixels for a slim skin', () => {
    const meshes = meshesOf(buildPlayerModel(makeTexture(64, 64), true))
    const armWidths = [meshes[4], meshes[6]].map((mesh) => boxWidthOf(mesh!))

    expect(armWidths).toEqual([3, 3])
  })

  it('builds only the head overlay for a legacy 64x32 skin and keeps its UVs finite', () => {
    const group = buildPlayerModel(makeTexture(64, 32), false)
    const meshes = meshesOf(group)

    expect(meshes).toHaveLength(7)
    expect(boxWidthOf(meshes[1]!)).toBe(9)

    for (const mesh of meshes) {
      const uv = mesh.geometry.getAttribute('uv') as THREE.BufferAttribute
      for (let index = 0; index < uv.count; index += 1) {
        expect(Number.isFinite(uv.getX(index))).toBe(true)
        expect(Number.isFinite(uv.getY(index))).toBe(true)
      }
    }
  })

  it('returns an empty group when the texture image is not an image element', () => {
    const texture = new THREE.Texture()
    texture.image = { width: 64, height: 64 }

    expect(buildPlayerModel(texture, false).children).toHaveLength(0)
  })
})
