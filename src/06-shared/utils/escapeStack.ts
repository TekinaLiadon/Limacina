type EscapeHandler = () => void

const escapeStack: EscapeHandler[] = []
let isListenerBound = false

const handleWindowKeydown = (event: KeyboardEvent): void => {
  if (event.key !== 'Escape') return
  if (event.repeat || event.defaultPrevented) return
  const topHandler = escapeStack[escapeStack.length - 1]
  if (!topHandler) return
  topHandler()
}

type FocusLayerEntry = { token: symbol }

const focusLayers: FocusLayerEntry[] = []

export function pushFocusLayer(token: symbol): () => void {
  const entry: FocusLayerEntry = { token }
  focusLayers.push(entry)
  return (): void => {
    const index = focusLayers.indexOf(entry)
    if (index !== -1) focusLayers.splice(index, 1)
  }
}

export function isTopFocusLayer(token: symbol): boolean {
  const last = focusLayers[focusLayers.length - 1]
  return last !== undefined && last.token === token
}

export function pushEscapeHandler(handler: EscapeHandler): () => void {
  escapeStack.push(handler)
  if (!isListenerBound) {
    window.addEventListener('keydown', handleWindowKeydown)
    isListenerBound = true
  }
  return (): void => {
    const index = escapeStack.indexOf(handler)
    if (index !== -1) escapeStack.splice(index, 1)
    if (escapeStack.length !== 0 || !isListenerBound) return
    window.removeEventListener('keydown', handleWindowKeydown)
    isListenerBound = false
  }
}
