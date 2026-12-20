import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'
import { reportError } from '@/06-shared'
import {
  closeWindow,
  isWindowMaximized,
  minimizeWindow,
  onWindowResized,
  toggleMaximizeWindow,
  type UnlistenFn,
} from '@/06-shared/api'

export interface WindowControls {
  isMaximized: Ref<boolean>
  minimize: () => Promise<void>
  toggleMaximize: () => Promise<void>
  close: () => Promise<void>
}

export function useWindowControls(): WindowControls {
  const isMaximized = ref<boolean>(false)
  let unlistenResize: UnlistenFn | undefined
  let disposed = false

  const refreshMaximized = async (): Promise<void> => {
    try {
      isMaximized.value = await isWindowMaximized()
    } catch (e: unknown) {
      reportError('Не удалось узнать состояние окна', e)
    }
  }

  const runWindowAction = async (action: () => Promise<void>, message: string): Promise<void> => {
    try {
      await action()
    } catch (e: unknown) {
      reportError(message, e)
    }
  }

  onMounted(async (): Promise<void> => {
    await refreshMaximized()
    if (disposed) return
    try {
      const unlisten = await onWindowResized((): void => {
        void refreshMaximized()
      })
      if (disposed) {
        unlisten()
        return
      }
      unlistenResize = unlisten
    } catch (e: unknown) {
      reportError('Не удалось подписаться на изменение размера окна', e)
    }
  })

  onBeforeUnmount((): void => {
    disposed = true
    unlistenResize?.()
    unlistenResize = undefined
  })

  return {
    isMaximized,
    minimize: (): Promise<void> => runWindowAction(minimizeWindow, 'Не удалось свернуть окно'),
    toggleMaximize: (): Promise<void> => runWindowAction(toggleMaximizeWindow, 'Не удалось развернуть окно'),
    close: (): Promise<void> => runWindowAction(closeWindow, 'Не удалось закрыть окно'),
  }
}
