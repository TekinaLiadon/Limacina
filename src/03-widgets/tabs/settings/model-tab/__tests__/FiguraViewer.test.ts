import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import { shallowRef, type Ref, type ShallowRef } from 'vue'
import type * as THREE from 'three'
import type { FiguraViewerSource } from '@/04-features'
import type { ViewerControls } from '@/06-shared'
import FiguraViewer from '../FiguraViewer.vue'

interface FiguraViewerOptions {
  onTextureError?: (url: string) => void
  enableZoom?: boolean
}

interface ViewerCall {
  source: FiguraViewerSource | null
  controls: ViewerControls
  options: FiguraViewerOptions
}

interface ViewerProps {
  source: FiguraViewerSource | null
  ariaLabel?: string
}

const useFiguraViewerMock = vi.hoisted(() => vi.fn())

vi.mock('@/04-features', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/04-features')>()),
  useFiguraViewer: useFiguraViewerMock,
}))

const calls: ViewerCall[] = []

const sourceOf = (): FiguraViewerSource => ({
  model: {
    resolution: { width: 64, height: 64 },
    textureSize: { width: 64, height: 64 },
    nodes: [],
    roots: [],
  },
  texturePng: new Uint8Array([0x89, 0x50, 0x4e, 0x47]),
})

const mountViewer = (props: ViewerProps, slots: Record<string, string> = {}): VueWrapper =>
  mount(FiguraViewer, { props, slots, attachTo: document.body })

const fullscreenOverlay = (): HTMLElement | null =>
  document.body.querySelector<HTMLElement>('.viewer-3d-fullscreen__overlay')

const fullscreenPanel = (): HTMLElement | null =>
  document.body.querySelector<HTMLElement>('.viewer-3d-fullscreen__content')

beforeEach((): void => {
  calls.length = 0
  useFiguraViewerMock.mockImplementation((
    _container: Ref<HTMLDivElement | null>,
    source: Ref<FiguraViewerSource | null>,
    controls: ViewerControls,
    options: FiguraViewerOptions,
  ): { modelGroup: ShallowRef<THREE.Group | null> } => {
    calls.push({ source: source.value, controls, options })
    return { modelGroup: shallowRef<THREE.Group | null>(null) }
  })
})

afterEach((): void => {
  document.body.innerHTML = ''
  useFiguraViewerMock.mockReset()
})

describe('FiguraViewer on the shared viewer chrome', () => {
  it('renders the canvas inside the common viewer frame and keeps its own block class', () => {
    const wrapper = mountViewer({ source: null })

    expect(wrapper.find('.viewer-3d').exists()).toBe(true)
    expect(wrapper.find('.figura-viewer').exists()).toBe(true)
    expect(wrapper.find('.viewer-3d .figura-viewer__canvas').exists()).toBe(true)

    wrapper.unmount()
  })

  it('drops its own popup copy and the one-button panel', () => {
    const wrapper = mountViewer({ source: sourceOf() })

    expect(wrapper.find('.figura-viewer__fullscreen-overlay').exists()).toBe(false)
    expect(wrapper.find('.figura-viewer__fullscreen-content').exists()).toBe(false)
    expect(wrapper.find('.figura-viewer__actions').exists()).toBe(false)
    expect(wrapper.find('button[aria-label="Развернуть на весь экран"]').exists()).toBe(true)

    wrapper.unmount()
  })

  it('opens the fullscreen view through the shared popup with the canvas moved, not copied', async () => {
    const wrapper = mountViewer({ source: sourceOf(), ariaLabel: 'Просмотр аватара' })
    const canvas = document.querySelector('.figura-viewer__canvas')

    await wrapper.find('button[aria-label="Развернуть на весь экран"]').trigger('click')
    await wrapper.vm.$nextTick()

    expect(fullscreenPanel()).not.toBeNull()
    expect(fullscreenPanel()?.getAttribute('aria-label')).toBe('Просмотр аватара')
    expect(fullscreenPanel()?.querySelector('.figura-viewer__canvas')).not.toBeNull()
    expect(document.querySelectorAll('.figura-viewer__canvas')).toHaveLength(1)
    expect(document.querySelector('.figura-viewer__canvas')).toBe(canvas)
    expect(fullscreenOverlay()?.style.display).not.toBe('none')

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await wrapper.vm.$nextTick()

    expect(fullscreenOverlay()?.style.display).toBe('none')

    wrapper.unmount()
  })

  it('names the canvas and the fullscreen dialog from the ariaLabel prop', async () => {
    const wrapper = mountViewer({ source: sourceOf(), ariaLabel: 'Аватар персонажа' })

    expect(wrapper.find('.figura-viewer__canvas').attributes('aria-label')).toBe('Аватар персонажа')

    await wrapper.find('button[aria-label="Развернуть на весь экран"]').trigger('click')
    await wrapper.vm.$nextTick()

    expect(fullscreenPanel()?.getAttribute('aria-label')).toBe('Аватар персонажа')

    wrapper.unmount()
  })

  it('keeps the default aria label', () => {
    const wrapper = mountViewer({ source: null })

    expect(wrapper.find('.figura-viewer__canvas').attributes('aria-label')).toBe('Просмотр аватара Figura')

    wrapper.unmount()
  })

  it('hands the source prop and the injected controls to the figura composable', () => {
    const source = sourceOf()
    const wrapper = mountViewer({ source })
    const [call] = calls

    expect(call?.source).toEqual(source)
    expect(call?.controls).toBeDefined()
    expect(call?.options.enableZoom).toBe(true)

    wrapper.unmount()
  })

  it('shows the empty slot inside the viewer frame without its panels', () => {
    const wrapper = mountViewer({ source: null }, { empty: 'Выберите аватар' })

    expect(wrapper.find('.viewer-3d').text()).toContain('Выберите аватар')
    expect(wrapper.find('.viewer-3d__pill').exists()).toBe(false)
    expect(wrapper.find('.viewer-3d__panel').exists()).toBe(false)

    wrapper.unmount()
  })

  it('emits texture-error when the composable reports a texture failure', async () => {
    const wrapper = mountViewer({ source: null })

    calls[0]?.options.onTextureError?.('blob:broken')
    await wrapper.vm.$nextTick()

    expect(wrapper.emitted('texture-error')).toHaveLength(1)

    wrapper.unmount()
  })
})
