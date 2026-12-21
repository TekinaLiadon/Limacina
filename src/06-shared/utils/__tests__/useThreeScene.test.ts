import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { ref, type Ref } from 'vue'
import * as THREE from 'three'
import { withSetup } from '@/test-support/withSetup'
import { useThreeScene } from '../useThreeScene'

const rendererOptions = vi.hoisted(() => [] as (Record<string, unknown> | undefined)[])

vi.mock('three', async (importOriginal) => {
  const actual = await importOriginal<typeof import('three')>()
  class FakeWebGLRenderer {
    domElement: HTMLCanvasElement = document.createElement('canvas')
    setSize = vi.fn()
    setPixelRatio = vi.fn()
    render = vi.fn()
    dispose = vi.fn()
    forceContextLoss = vi.fn()
    constructor(options?: Record<string, unknown>) {
      rendererOptions.push(options)
    }
  }
  return { ...actual, WebGLRenderer: FakeWebGLRenderer }
})

const orbitControlsState = vi.hoisted(() => ({
  updateReturns: [] as boolean[],
  defaultUpdate: false,
}))

vi.mock('three/addons/controls/OrbitControls.js', () => ({
  OrbitControls: class FakeOrbitControls {
    enableDamping = false
    dampingFactor = 0
    enableZoom = false
    enablePan = false
    minPolarAngle = 0
    maxPolarAngle = Math.PI
    autoRotate = false
    autoRotateSpeed = 0
    listeners: Record<string, (() => void)[]> = {}
    update(): boolean {
      const next = orbitControlsState.updateReturns.shift()
      return next === undefined ? orbitControlsState.defaultUpdate : next
    }
    dispose(): void {}
    addEventListener(type: string, listener: () => void): void {
      if (!this.listeners[type]) this.listeners[type] = []
      this.listeners[type].push(listener)
    }
    removeEventListener(type: string, listener: () => void): void {
      const list = this.listeners[type]
      if (!list) return
      this.listeners[type] = list.filter((item) => item !== listener)
    }
    dispatchEvent(event: { type: string }): void {
      const list = this.listeners[event.type]
      if (!list) return
      list.forEach((listener) => listener())
    }
  },
}))

describe('useThreeScene', () => {
  beforeEach(() => {
    vi.stubGlobal('requestAnimationFrame', vi.fn((): number => 1))
    vi.stubGlobal('cancelAnimationFrame', vi.fn())
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe(): void {}
        unobserve(): void {}
        disconnect(): void {}
      },
    )
  })

  afterEach(() => {
    Reflect.deleteProperty(document, 'visibilityState')
    vi.unstubAllGlobals()
  })

  const makeContainer = (width: number, height: number): Ref<HTMLDivElement | null> => {
    const el = document.createElement('div')
    Object.defineProperty(el, 'clientWidth', { value: width, configurable: true })
    Object.defineProperty(el, 'clientHeight', { value: height, configurable: true })
    return ref<HTMLDivElement | null>(el)
  }

  const setVisibilityState = (state: 'visible' | 'hidden'): void => {
    Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
  }

  it('falls back to a finite camera aspect when the container is hidden', () => {
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container))

    expect(result.camera.value).not.toBeNull()
    expect(result.camera.value?.aspect).toBe(1)

    unmount()
    expect(result.camera.value).toBeNull()
  })

  it('keeps the canvas transparent and the scene without a background for the transparent option', () => {
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container, { background: 'transparent' }))

    expect(result.scene.value?.background).toBeNull()
    expect(rendererOptions[rendererOptions.length - 1]?.alpha).toBe(true)
    document.documentElement.setAttribute('data-theme', 'default-light')
    expect(result.scene.value?.background).toBeNull()
    document.documentElement.removeAttribute('data-theme')
    unmount()
  })

  it('accepts a numeric scene background', () => {
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container, { background: 0x112233 }))

    const background = result.scene.value?.background
    expect(background).toBeInstanceOf(THREE.Color)
    expect((background as THREE.Color).getHex()).toBe(0x112233)

    unmount()
  })

  it('accepts a CSS color string as the scene background', () => {
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container, { background: '#ff8800' }))

    const background = result.scene.value?.background
    expect(background).toBeInstanceOf(THREE.Color)
    expect((background as THREE.Color).getHex()).toBe(0xff8800)

    unmount()
  })

  it('re-resolves the CSS background when the data-theme attribute changes', async () => {
    const computedStyle = {
      getPropertyValue: (prop: string): string => (prop === '--viewer-bg' ? '#111111' : ''),
    }
    vi.spyOn(window, 'getComputedStyle').mockImplementation(
      (() => computedStyle) as unknown as typeof window.getComputedStyle,
    )
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container))

    await Promise.resolve()
    expect((result.scene.value?.background as THREE.Color | null)?.getHex()).toBe(0x111111)

    computedStyle.getPropertyValue = (prop: string): string => (prop === '--viewer-bg' ? '#222222' : '')
    document.documentElement.setAttribute('data-theme', 'lime-light')
    await vi.waitFor(() => {
      expect((result.scene.value?.background as THREE.Color | null)?.getHex()).toBe(0x222222)
    })

    document.documentElement.removeAttribute('data-theme')
    unmount()
  })

  it('keeps the explicit background option across theme changes', async () => {
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container, { background: '#ff8800' }))

    document.documentElement.setAttribute('data-theme', 'lime-light')
    await vi.waitFor(() => {
      expect((result.scene.value?.background as THREE.Color | null)?.getHex()).toBe(0xff8800)
    })

    document.documentElement.removeAttribute('data-theme')
    unmount()
  })

  it('cancels the pending animation frame handle on unmount', () => {
    const cancelFrame = vi.fn()
    vi.stubGlobal('requestAnimationFrame', vi.fn((): number => 42))
    vi.stubGlobal('cancelAnimationFrame', cancelFrame)
    const container = makeContainer(300, 300)
    const { unmount } = withSetup(() => useThreeScene(container))

    unmount()

    expect(cancelFrame).toHaveBeenCalledWith(42)
  })

  it('does not schedule frames while the container has zero size', () => {
    const raf = vi.fn((): number => 1)
    vi.stubGlobal('requestAnimationFrame', raf)
    const container = makeContainer(0, 0)
    const { unmount } = withSetup(() => useThreeScene(container))

    expect(raf).not.toHaveBeenCalled()

    unmount()
  })

  it('schedules a frame for a visible container', () => {
    const raf = vi.fn((): number => 1)
    vi.stubGlobal('requestAnimationFrame', raf)
    const container = makeContainer(300, 300)
    const { unmount } = withSetup(() => useThreeScene(container))

    expect(raf).toHaveBeenCalledTimes(1)

    unmount()
  })

  it('resumes scheduling when the container regains its size', () => {
    const raf = vi.fn((): number => 1)
    vi.stubGlobal('requestAnimationFrame', raf)
    const container = makeContainer(0, 0)
    const { unmount } = withSetup(() => useThreeScene(container))
    expect(raf).not.toHaveBeenCalled()

    const el = container.value as HTMLDivElement
    Object.defineProperty(el, 'clientWidth', { value: 300 })
    Object.defineProperty(el, 'clientHeight', { value: 300 })
    window.dispatchEvent(new Event('resize'))

    expect(raf).toHaveBeenCalledTimes(1)

    unmount()
  })

  it('pauses scheduling while the document is hidden and resumes on visibility', () => {
    const raf = vi.fn((): number => 1)
    const cancel = vi.fn()
    vi.stubGlobal('requestAnimationFrame', raf)
    vi.stubGlobal('cancelAnimationFrame', cancel)
    const container = makeContainer(300, 300)
    const { unmount } = withSetup(() => useThreeScene(container))
    expect(raf).toHaveBeenCalledTimes(1)

    setVisibilityState('hidden')
    document.dispatchEvent(new Event('visibilitychange'))
    expect(cancel).toHaveBeenCalledWith(1)
    expect(raf).toHaveBeenCalledTimes(1)

    setVisibilityState('visible')
    document.dispatchEvent(new Event('visibilitychange'))
    expect(raf).toHaveBeenCalledTimes(2)

    unmount()
  })

  it('keeps the loop paused when the document stays hidden across a resize', () => {
    const raf = vi.fn((): number => 1)
    vi.stubGlobal('requestAnimationFrame', raf)
    const container = makeContainer(0, 0)
    const { unmount } = withSetup(() => useThreeScene(container))
    setVisibilityState('hidden')

    const el = container.value as HTMLDivElement
    Object.defineProperty(el, 'clientWidth', { value: 300 })
    Object.defineProperty(el, 'clientHeight', { value: 300 })
    window.dispatchEvent(new Event('resize'))
    expect(raf).not.toHaveBeenCalled()

    unmount()
  })

  it('releases the WebGL context before disposing the renderer', () => {
    const container = ref<HTMLDivElement | null>(document.createElement('div'))
    const { result, unmount } = withSetup(() => useThreeScene(container))
    const renderer = result.renderer.value as unknown as { dispose: Mock; forceContextLoss: Mock }
    const teardown: string[] = []
    renderer.forceContextLoss.mockImplementation((): void => {
      teardown.push('context-loss')
    })
    renderer.dispose.mockImplementation((): void => {
      teardown.push('dispose')
    })

    unmount()

    expect(teardown).toEqual(['context-loss', 'dispose'])
  })
})

interface RafQueue {
  raf: Mock<(callback: FrameRequestCallback) => number>
  cancel: Mock<(id: number) => void>
  pending: { id: number; callback: FrameRequestCallback }[]
  drain: (limit: number) => number
  scheduled: () => number
}

function createRafQueue(): RafQueue {
  const pending: { id: number; callback: FrameRequestCallback }[] = []
  let nextId = 1
  const raf = vi.fn((callback: FrameRequestCallback): number => {
    const id = nextId++
    pending.push({ id, callback })
    return id
  })
  const cancel = vi.fn((id: number): void => {
    const index = pending.findIndex((entry) => entry.id === id)
    if (index !== -1) pending.splice(index, 1)
  })
  const drain = (limit: number): number => {
    let executed = 0
    while (pending.length > 0 && executed < limit) {
      const entry = pending.shift()
      if (!entry) break
      entry.callback(16)
      executed += 1
    }
    return executed
  }
  return {
    raf,
    cancel,
    pending,
    drain,
    scheduled: (): number => pending.length,
  }
}

describe('useThreeScene on-demand render', () => {
  beforeEach(() => {
    orbitControlsState.updateReturns = []
    orbitControlsState.defaultUpdate = false
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe(): void {}
        unobserve(): void {}
        disconnect(): void {}
      },
    )
  })

  const makeBox = (width: number, height: number): Ref<HTMLDivElement | null> => {
    const el = document.createElement('div')
    Object.defineProperty(el, 'clientWidth', { value: width, configurable: true })
    Object.defineProperty(el, 'clientHeight', { value: height, configurable: true })
    return ref<HTMLDivElement | null>(el)
  }

  const setVisibilityState = (state: 'visible' | 'hidden'): void => {
    Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
  }

  const mountVisible = (width = 300, height = 300): { result: ReturnType<typeof useThreeScene>; unmount: () => void } => {
    const container = makeBox(width, height)
    setVisibilityState('visible')
    return withSetup(() => useThreeScene(container))
  }

  it('TC-1: static viewer draws one frame at start and then keeps no scheduled frame', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const { result, unmount } = mountVisible()

    const executed = queue.drain(20)
    expect(executed).toBeLessThanOrEqual(1)
    expect(result.renderer.value?.render).toHaveBeenCalledTimes(1)
    expect(queue.scheduled()).toBe(0)

    const idle = queue.drain(20)
    expect(idle).toBe(0)
    expect(result.renderer.value?.render).toHaveBeenCalledTimes(1)

    unmount()
  })

  it('TC-2: resize draws exactly one frame and stops', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const { result, unmount } = mountVisible()
    queue.drain(20)
    const render = result.renderer.value?.render as Mock
    render.mockClear()
    queue.raf.mockClear()

    window.dispatchEvent(new Event('resize'))

    const executed = queue.drain(20)
    expect(executed).toBeLessThanOrEqual(1)
    expect(render).toHaveBeenCalledTimes(1)
    expect(queue.scheduled()).toBe(0)
    unmount()
  })

  it('TC-2: theme change draws exactly one frame and stops', async () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const { result, unmount } = mountVisible()
    queue.drain(20)
    const render = result.renderer.value?.render as Mock
    render.mockClear()

    document.documentElement.setAttribute('data-theme', 'lime-dark')
    await vi.waitFor(() => {
      queue.drain(20)
      expect(render).toHaveBeenCalled()
    })
    expect(render).toHaveBeenCalledTimes(1)
    expect(queue.scheduled()).toBe(0)

    document.documentElement.removeAttribute('data-theme')
    unmount()
  })

  it('TC-2: controls change event draws exactly one frame and stops', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const { result, unmount } = mountVisible()
    queue.drain(20)
    const render = result.renderer.value?.render as Mock
    render.mockClear()

    const controls = result.getOrbitControls()
    controls?.dispatchEvent({ type: 'change' })

    const executed = queue.drain(20)
    expect(executed).toBeLessThanOrEqual(1)
    expect(render).toHaveBeenCalledTimes(1)
    expect(queue.scheduled()).toBe(0)
    unmount()
  })

  it('TC-3: autoRotate keeps frames while enabled and stops after it is disabled', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const container = makeBox(300, 300)
    setVisibilityState('visible')
    const { result, unmount } = withSetup(() => useThreeScene(container, { autoRotate: true }))
    const controls = result.getOrbitControls()
    if (!controls) throw new Error('controls missing')
    expect(controls.autoRotate).toBe(true)

    const spinning = queue.drain(20)
    expect(spinning).toBe(20)
    expect(result.renderer.value?.render).toHaveBeenCalled()

    controls.autoRotate = false
    queue.drain(20)
    expect(queue.scheduled()).toBe(0)
    const render = result.renderer.value?.render as Mock
    render.mockClear()
    const idle = queue.drain(20)
    expect(idle).toBe(0)
    expect(render).not.toHaveBeenCalled()
    unmount()
  })

  it('TC-3: damping keeps frames while update returns true and stops on false', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const { result, unmount } = mountVisible()
    const controls = result.getOrbitControls()
    if (!controls) throw new Error('controls missing')
    controls.enableDamping = true
    orbitControlsState.updateReturns = [true, true, true, false, false, false]

    const moving = queue.drain(20)
    expect(moving).toBe(4)
    expect(queue.scheduled()).toBe(0)
    const render = result.renderer.value?.render as Mock
    render.mockClear()
    const idle = queue.drain(20)
    expect(idle).toBe(0)
    expect(render).not.toHaveBeenCalled()
    unmount()
  })

  it('TC-3: hidden tab keeps no frames and returning visibility draws one frame', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const { result, unmount } = mountVisible()
    queue.drain(20)
    const render = result.renderer.value?.render as Mock
    render.mockClear()

    setVisibilityState('hidden')
    document.dispatchEvent(new Event('visibilitychange'))
    expect(queue.scheduled()).toBe(0)
    const hidden = queue.drain(20)
    expect(hidden).toBe(0)
    expect(render).not.toHaveBeenCalled()

    setVisibilityState('visible')
    document.dispatchEvent(new Event('visibilitychange'))
    const back = queue.drain(20)
    expect(back).toBeLessThanOrEqual(1)
    expect(render).toHaveBeenCalledTimes(1)
    expect(queue.scheduled()).toBe(0)
    unmount()
  })

  it('TC-3: zero size keeps no frames and regaining size draws one frame', () => {
    const queue = createRafQueue()
    vi.stubGlobal('requestAnimationFrame', queue.raf)
    vi.stubGlobal('cancelAnimationFrame', queue.cancel)
    const container = makeBox(0, 0)
    setVisibilityState('visible')
    const { result, unmount } = withSetup(() => useThreeScene(container))
    expect(queue.scheduled()).toBe(0)
    const render = result.renderer.value?.render as Mock
    render.mockClear()

    const el = container.value as HTMLDivElement
    Object.defineProperty(el, 'clientWidth', { value: 300 })
    Object.defineProperty(el, 'clientHeight', { value: 300 })
    window.dispatchEvent(new Event('resize'))

    const back = queue.drain(20)
    expect(back).toBeLessThanOrEqual(1)
    expect(render).toHaveBeenCalledTimes(1)
    expect(queue.scheduled()).toBe(0)
    unmount()
  })
})
