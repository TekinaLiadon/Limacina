import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { reportError } from './reportError'
import { matchesExtension } from './utils'

interface FileDropOptions {
  accept: readonly string[]
  onDrop: (path: string) => void
  onError: (message: string) => void
  enabled?: (() => boolean) | undefined
}

export function useFileDrop(options: FileDropOptions): { isDragOver: Ref<boolean> } {
  const isDragOver = ref<boolean>(false)
  let unlisten: (() => void) | null = null
  let disposed = false
  let starting = false

  const stop = (): void => {
    isDragOver.value = false
    if (unlisten !== null) {
      unlisten()
      unlisten = null
    }
  }

  const start = async (): Promise<void> => {
    if (starting || unlisten !== null) return
    starting = true
    try {
      const stopListening = await getCurrentWebview().onDragDropEvent((event) => {
        const { payload } = event
        if (payload.type === 'leave') {
          isDragOver.value = false
          return
        }
        if (options.enabled !== undefined && !options.enabled()) return
        if (payload.type === 'enter') {
          if (payload.paths.some((path) => matchesExtension(path, options.accept))) {
            isDragOver.value = true
          }
          return
        }
        if (payload.type === 'drop') {
          isDragOver.value = false
          const acceptedPath = payload.paths.find((path) => matchesExtension(path, options.accept))
          if (acceptedPath !== undefined) {
            options.onDrop(acceptedPath)
            return
          }
          if (payload.paths.length > 0) {
            options.onError(`Допустимый формат: .${options.accept.join(', .')}`)
          }
        }
      })
      if (disposed) {
        stopListening()
        return
      }
      unlisten = stopListening
    } catch (e: unknown) {
      reportError('Не удалось включить приём файлов перетаскиванием', e)
    } finally {
      starting = false
    }
  }

  onMounted((): void => {
    void start()
  })

  onBeforeUnmount((): void => {
    disposed = true
    stop()
  })

  return { isDragOver }
}
