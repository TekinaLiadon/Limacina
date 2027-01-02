import { watch, type Ref } from 'vue'
import type * as THREE from 'three'
import type { ViewerControls } from '@/06-shared'
import { useViewerModel } from '@/04-features/viewer/useViewerModel'
import { fitToView } from '@/04-features/viewer/useViewerCamera'
import { buildPlayerModel } from './skinModelBuilder'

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
