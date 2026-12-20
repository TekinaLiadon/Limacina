import { ref } from 'vue'
import { defineStore } from 'pinia'
import type { ConfirmOptions, ConfirmTone, NotificationTone } from '@/06-shared'

export const useNotificationStore = defineStore('notification', () => {
  const message = ref<string>('')
  const visible = ref<boolean>(false)
  const tone = ref<NotificationTone | undefined>(undefined)
  const popupMessage = ref<string>('')
  const popupVisible = ref<boolean>(false)
  const popupTone = ref<ConfirmTone | undefined>(undefined)
  const popupConfirmLabel = ref<string | undefined>(undefined)
  const popupCancelLabel = ref<string | undefined>(undefined)
  let timer: ReturnType<typeof setTimeout> | null = null
  let popupResolve: ((value: boolean) => void) | null = null

  function show(text: string, duration: number = 3000, nextTone?: NotificationTone): void {
    hide()
    message.value = text
    tone.value = nextTone
    visible.value = true

    timer = setTimeout(() => {
      timer = null
      visible.value = false
      tone.value = undefined
    }, duration)
  }

  function hide(): void {
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
    visible.value = false
    tone.value = undefined
  }

  function confirm(text: string, options: ConfirmOptions = {}): Promise<boolean> {
    if (popupResolve !== null) popupResolve(false)
    return new Promise((resolve) => {
      popupMessage.value = text
      popupTone.value = options.tone
      popupConfirmLabel.value = options.confirmLabel
      popupCancelLabel.value = options.cancelLabel
      popupVisible.value = true
      popupResolve = resolve
    })
  }

  async function runConfirmed(text: string, action: () => Promise<void> | void): Promise<void> {
    const confirmed = await confirm(text)
    if (!confirmed) return
    await action()
  }

  function resolvePopup(result: boolean): void {
    if (popupResolve !== null) popupResolve(result)

    popupVisible.value = false
    popupMessage.value = ''
    popupTone.value = undefined
    popupConfirmLabel.value = undefined
    popupCancelLabel.value = undefined
    popupResolve = null
  }

  return {
    message,
    visible,
    tone,
    popupMessage,
    popupVisible,
    popupTone,
    popupConfirmLabel,
    popupCancelLabel,
    show,
    hide,
    confirm,
    runConfirmed,
    resolvePopup,
  }
})
