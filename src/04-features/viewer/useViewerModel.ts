import { onBeforeUnmount, shallowRef, watch, type Ref, type ShallowRef } from 'vue'
import type * as THREE from 'three'
import type { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import { createManagedTextureLoader, removeGroupFromScene, useThreeScene, type ViewerControls } from '@/06-shared'
import { useViewerCamera } from './useViewerCamera'

export interface ViewerModelApi {
  camera: ShallowRef<THREE.PerspectiveCamera | null>
  getOrbitControls: () => OrbitControls | null
  setFitDistance: (distance: number) => void
  modelBoundingSphereRadius: () => number | null
  invalidate?: () => void
}

export interface ViewerModelOptions {
  build: (texture: THREE.Texture, scene: THREE.Scene) => THREE.Group
  onModelShown: (group: THREE.Group, texture: THREE.Texture, api: ViewerModelApi) => void
  onModelCleared?: () => void
  onTextureError?: (url: string) => void
  enableZoom?: boolean
  background?: number | string | undefined
}

export function useViewerModel(
  container: Ref<HTMLDivElement | null>,
  controls: ViewerControls,
  options: ViewerModelOptions,
): {
  modelGroup: ShallowRef<THREE.Group | null>
  loadModel: (url: string) => void
  showModel: (texture: THREE.Texture) => void
  rebuildModel: () => void
  clearModel: () => void
  invalidate: () => void
} {
  const { scene, camera, getOrbitControls, invalidate } = useThreeScene(container, {
    enableZoom: options.enableZoom ?? false,
    autoRotate: false,
    background: options.background,
  })
  const modelGroup = shallowRef<THREE.Group | null>(null)
  const textureLoader = createManagedTextureLoader(scene)
  let currentTexture: THREE.Texture | null = null
  let currentUrl: string | null = null

  const api: ViewerModelApi = {
    camera,
    getOrbitControls,
    invalidate,
    ...useViewerCamera(
      { camera, getOrbitControls, invalidate },
      modelGroup,
      controls,
    ),
  }

  function showModel(texture: THREE.Texture): void {
    const target = scene.value
    if (!target) return

    removeGroupFromScene(scene, modelGroup)
    const model = options.build(texture, target)
    target.add(model)
    modelGroup.value = model
    currentTexture = texture
    options.onModelShown(model, texture, api)
    invalidate()
  }

  function clearModel(): void {
    textureLoader.cancel()
    removeGroupFromScene(scene, modelGroup)
    currentTexture = null
    currentUrl = null
    options.onModelCleared?.()
    invalidate()
  }

  function rebuildModel(): void {
    if (currentTexture) {
      showModel(currentTexture)
      invalidate()
    }
  }

  function loadModel(url: string): void {
    currentUrl = url
    textureLoader.load(url, (texture) => {
      showModel(texture)
    }, (failedUrl) => {
      options.onTextureError?.(failedUrl)
    })
  }

  watch(scene, (s) => {
    if (s && currentUrl) loadModel(currentUrl)
  })

  onBeforeUnmount(() => {
    clearModel()
    textureLoader.dispose()
  })

  return { modelGroup, loadModel, showModel, rebuildModel, clearModel, invalidate }
}
