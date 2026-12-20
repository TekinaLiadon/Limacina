import { nextTick } from 'vue'
import { vi } from 'vitest'

export const stubOffsetParent = (): (() => void) => {
  const original = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetParent')
  Object.defineProperty(HTMLElement.prototype, 'offsetParent', {
    configurable: true,
    get: (): Element | null => document.body,
  })
  return (): void => {
    if (original) Object.defineProperty(HTMLElement.prototype, 'offsetParent', original)
  }
}

export const stubMatchMedia = (matches = false): void => {
  vi.stubGlobal('matchMedia', vi.fn().mockReturnValue({ matches }))
}

interface ScrollIntoViewRecorder {
  calls: Element[]
  reset: () => void
  restore: () => void
}

export const stubScrollIntoView = (): ScrollIntoViewRecorder => {
  const calls: Element[] = []
  const original = Element.prototype.scrollIntoView
  Element.prototype.scrollIntoView = function scrollIntoViewStub(this: Element): void {
    calls.push(this)
  }
  return {
    calls,
    reset: (): void => {
      calls.length = 0
    },
    restore: (): void => {
      Element.prototype.scrollIntoView = original
    },
  }
}

interface FakeMediaQueryList {
  media: string
  matches: boolean
  onchange: ((event: MediaQueryListEvent) => void) | null
  listeners: Set<(event: MediaQueryListEvent) => void>
  addEventListener: (type: string, listener: (event: MediaQueryListEvent) => void) => void
  removeEventListener: (type: string, listener: (event: MediaQueryListEvent) => void) => void
  addListener: (listener: (event: MediaQueryListEvent) => void) => void
  removeListener: (listener: (event: MediaQueryListEvent) => void) => void
  dispatchEvent: () => boolean
}

interface ResponsiveMatchMedia {
  matchMedia: (query: string) => FakeMediaQueryList
  reset: () => void
  setViewport: (width: number, height?: number) => Promise<void>
}

const numericThreshold = (match: RegExpMatchArray | null): number | null =>
  match === null ? null : Number(match[1] ?? 0)

const mediaMatches = (query: string, width: number, height: number): boolean => {
  if (query.includes('prefers-reduced-motion') || query.includes('hover: none')) return false
  const maxWidth = numericThreshold(query.match(/max-width:\s*(\d+)px/))
  const minWidth = numericThreshold(query.match(/min-width:\s*(\d+)px/))
  const maxHeight = numericThreshold(query.match(/max-height:\s*(\d+)px/))
  const minHeight = numericThreshold(query.match(/min-height:\s*(\d+)px/))
  if (maxWidth !== null && width > maxWidth) return false
  if (minWidth !== null && width < minWidth) return false
  if (maxHeight !== null && height > maxHeight) return false
  if (minHeight !== null && height < minHeight) return false
  return true
}

export const createResponsiveMatchMedia = (): ResponsiveMatchMedia => {
  const queries: FakeMediaQueryList[] = []

  const createMediaQueryList = (media: string): FakeMediaQueryList => {
    const listeners = new Set<(event: MediaQueryListEvent) => void>()
    const query: FakeMediaQueryList = {
      media,
      matches: mediaMatches(media, window.innerWidth, window.innerHeight),
      onchange: null,
      listeners,
      addEventListener: (_type: string, listener: (event: MediaQueryListEvent) => void): void => {
        listeners.add(listener)
      },
      removeEventListener: (_type: string, listener: (event: MediaQueryListEvent) => void): void => {
        listeners.delete(listener)
      },
      addListener: (listener: (event: MediaQueryListEvent) => void): void => {
        listeners.add(listener)
      },
      removeListener: (listener: (event: MediaQueryListEvent) => void): void => {
        listeners.delete(listener)
      },
      dispatchEvent: (): boolean => true,
    }
    queries.push(query)
    return query
  }

  const matchMedia = (query: string): FakeMediaQueryList => createMediaQueryList(query)

  const reset = (): void => {
    queries.length = 0
  }

  const setViewport = async (width: number, height = 900): Promise<void> => {
    window.innerWidth = width
    window.innerHeight = height
    for (const query of queries) {
      const matches = mediaMatches(query.media, width, height)
      if (matches === query.matches) continue
      query.matches = matches
      const event = { matches, media: query.media } as MediaQueryListEvent
      query.onchange?.(event)
      for (const listener of [...query.listeners]) listener(event)
    }
    window.dispatchEvent(new Event('resize'))
    await nextTick()
  }

  return { matchMedia, reset, setViewport }
}
