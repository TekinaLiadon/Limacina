import { onBeforeUnmount, watch } from 'vue'
import { pushEscapeHandler } from './escapeStack'

export function useEscape(isActive: () => boolean, handler: () => void): void {
  let unregister: (() => void) | null = null

  const release = (): void => {
    unregister?.()
    unregister = null
  }

  watch(
    isActive,
    (active: boolean): void => {
      release()
      if (active) unregister = pushEscapeHandler(handler)
    },
    { immediate: true },
  )

  onBeforeUnmount(release)
}
