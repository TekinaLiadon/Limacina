import { onBeforeUnmount, watch } from 'vue'
import { isTopFocusLayer, pushEscapeHandler, pushFocusLayer } from './escapeStack'

export function useEscape(isActive: () => boolean, handler: () => void, layerToken: symbol = Symbol()): void {
  let unregister: (() => void) | null = null
  let releaseLayer: (() => void) | null = null

  const release = (): void => {
    unregister?.()
    unregister = null
    releaseLayer?.()
    releaseLayer = null
  }

  const guarded = (): void => {
    if (!isTopFocusLayer(layerToken)) return
    handler()
  }

  watch(
    isActive,
    (active: boolean): void => {
      release()
      if (!active) return
      unregister = pushEscapeHandler(guarded)
      releaseLayer = pushFocusLayer(layerToken)
    },
    { immediate: true },
  )

  onBeforeUnmount(release)
}
