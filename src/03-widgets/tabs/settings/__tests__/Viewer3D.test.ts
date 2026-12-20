import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, type Ref } from 'vue'
import { mount, type VueWrapper } from '@vue/test-utils'
import { PopupShell } from '@/06-shared'
import { stubMatchMedia, stubOffsetParent } from '@/test-support/dom'
import Viewer3D from '../Viewer3D.vue'
import { useViewerControls } from '../viewerControls'

let restoreOffsetParent: () => void = () => {}

beforeAll((): void => {
  restoreOffsetParent = stubOffsetParent()
  stubMatchMedia()
})

afterAll((): void => {
  restoreOffsetParent()
  vi.unstubAllGlobals()
})

interface ViewerProps {
  fullscreen?: boolean
}

const mountViewer = (props: ViewerProps = {}) =>
  mount(Viewer3D, {
    props,
    slots: {
      default: '<div class="fake-canvas" />',
      bottom: '<button type="button" class="fake-bottom-btn">Действие</button>',
    },
    attachTo: document.body,
  })

const fullscreenOverlay = (): HTMLElement | null => document.body.querySelector('.popup-shell__overlay')

const fullscreenPanel = (): HTMLElement | null => document.body.querySelector('.viewer-3d-fullscreen__content')

const isOverlayHidden = (): boolean => fullscreenOverlay()?.style.display === 'none'

const openFullscreen = async (wrapper: VueWrapper): Promise<void> => {
  const baseToolbar = wrapper
    .findAllComponents({ name: 'ViewerToolbar' })
    .find((toolbar) => (toolbar.element as HTMLElement).closest('.viewer-3d') !== null)
  baseToolbar?.vm.$emit('toggle-fullscreen')
  await wrapper.vm.$nextTick()
}

const buttonByLabel = (label: string): HTMLButtonElement | null =>
  document.body.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)

const clickButton = async (wrapper: VueWrapper, label: string): Promise<void> => {
  const button = buttonByLabel(label)
  expect(button, `кнопка «${label}» не найдена`).not.toBeNull()
  button?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
  await wrapper.vm.$nextTick()
}

const pressEscape = async (wrapper: VueWrapper): Promise<void> => {
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
  await wrapper.vm.$nextTick()
}

describe('Viewer3D', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('keeps the fullscreen overlay hidden and inert initially', () => {
    mountViewer()

    expect(fullscreenOverlay()).not.toBeNull()
    expect(isOverlayHidden()).toBe(true)
  })

  it('renders the fullscreen overlay as a modal dialog with an accessible name', async () => {
    const wrapper = mountViewer()
    await openFullscreen(wrapper)

    const dialog = fullscreenPanel()
    expect(dialog).not.toBeNull()
    expect(dialog?.getAttribute('role')).toBe('dialog')
    expect(dialog?.getAttribute('aria-modal')).toBe('true')
    expect(dialog?.getAttribute('aria-label')).toBe('Просмотр 3D-модели')
    expect(fullscreenOverlay()?.classList.contains('viewer-3d-fullscreen__overlay')).toBe(true)
    expect(isOverlayHidden()).toBe(false)

    wrapper.unmount()
  })

  it('closes the fullscreen overlay on Escape', async () => {
    const wrapper = mountViewer()
    await openFullscreen(wrapper)
    expect(isOverlayHidden()).toBe(false)

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await wrapper.vm.$nextTick()

    expect(isOverlayHidden()).toBe(true)
    wrapper.unmount()
  })

  it('pulls the focus into the fullscreen overlay on Tab', async () => {
    const wrapper = mountViewer()
    await openFullscreen(wrapper)

    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }))

    const overlay = fullscreenOverlay()
    expect(overlay).not.toBeNull()
    expect(overlay?.contains(document.activeElement)).toBe(true)

    wrapper.unmount()
  })

  it('emits the fullscreen model update when the viewer asks to expand', async () => {
    const wrapper = mountViewer({ fullscreen: false })
    await wrapper.setProps({ 'onUpdate:fullscreen': vi.fn() })
    await openFullscreen(wrapper)

    expect(wrapper.emitted('update:fullscreen')).toEqual([[true]])
    expect(isOverlayHidden()).toBe(true)

    wrapper.unmount()
  })

  it('hands the default yaw to the injected controls', () => {
    const holder: { rotationY: Ref<number> | null } = { rotationY: null }
    const probe = defineComponent({
      setup(): void {
        const { rotationY } = useViewerControls()
        holder.rotationY = rotationY
      },
      render: () => h('div'),
    })

    mount(Viewer3D, {
      props: { defaultYaw: 180 },
      slots: { default: () => h(probe) },
      attachTo: document.body,
    })

    expect(holder.rotationY?.value).toBe(180)
  })
})

describe('Viewer3D fullscreen', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('expands and collapses through the fullscreen model and the panel button', async () => {
    const wrapper = mountViewer({ fullscreen: false })
    const canvas = document.querySelector('.fake-canvas')
    expect(isOverlayHidden()).toBe(true)

    await clickButton(wrapper, 'Развернуть на весь экран')

    expect(wrapper.emitted('update:fullscreen')).toEqual([[true]])
    expect(isOverlayHidden()).toBe(false)
    expect(document.querySelectorAll('.fake-canvas')).toHaveLength(1)
    expect(document.querySelector('.fake-canvas')).toBe(canvas)

    await clickButton(wrapper, 'Свернуть просмотр')

    expect(wrapper.emitted('update:fullscreen')).toEqual([[true], [false]])
    expect(isOverlayHidden()).toBe(true)
    expect(document.querySelectorAll('.fake-canvas')).toHaveLength(1)
    expect(document.querySelector('.fake-canvas')).toBe(canvas)

    wrapper.unmount()
  })

  it('follows an externally driven fullscreen model in both directions', async () => {
    const wrapper = mountViewer({ fullscreen: false })
    await wrapper.vm.$nextTick()

    expect(isOverlayHidden()).toBe(true)

    await wrapper.setProps({ fullscreen: true })

    expect(isOverlayHidden()).toBe(false)
    expect(document.querySelectorAll('.fake-canvas')).toHaveLength(1)

    await wrapper.setProps({ fullscreen: false })

    expect(isOverlayHidden()).toBe(true)
    expect(document.querySelectorAll('.fake-canvas')).toHaveLength(1)

    wrapper.unmount()
  })

  it('closes the fullscreen view on Escape, backdrop click and the collapse button', async () => {
    const wrapper = mountViewer()

    for (const closePath of ['escape', 'backdrop', 'button'] as const) {
      await clickButton(wrapper, 'Развернуть на весь экран')
      expect(isOverlayHidden()).toBe(false)

      if (closePath === 'escape') await pressEscape(wrapper)
      if (closePath === 'backdrop') {
        fullscreenOverlay()?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
        await wrapper.vm.$nextTick()
      }
      if (closePath === 'button') await clickButton(wrapper, 'Свернуть просмотр')

      expect(isOverlayHidden(), `путь закрытия: ${closePath}`).toBe(true)
    }

    expect(wrapper.emitted('update:fullscreen')).toEqual([[true], [false], [true], [false], [true], [false]])
    wrapper.unmount()
  })

  it('returns the focus to the expand button after the fullscreen view closes', async () => {
    const wrapper = mountViewer()
    const expandButton = buttonByLabel('Развернуть на весь экран')
    expect(expandButton).not.toBeNull()
    expandButton?.focus()
    expect(document.activeElement).toBe(expandButton)

    await clickButton(wrapper, 'Развернуть на весь экран')

    expect(isOverlayHidden()).toBe(false)
    expect(buttonByLabel('Развернуть на весь экран'), 'кнопка разворота должна остаться в DOM').not.toBeNull()

    await pressEscape(wrapper)
    await wrapper.vm.$nextTick()

    expect(document.activeElement).toBe(expandButton)
    wrapper.unmount()
  })

  it('closes only the top layer on Escape with two nested layers', async () => {
    const viewer = mountViewer()
    await clickButton(viewer, 'Развернуть на весь экран')
    expect(isOverlayHidden()).toBe(false)

    const upper = mount(PopupShell, {
      props: { visible: true, ariaLabel: 'Верхний слой' },
      slots: { default: '<button type="button" class="upper-btn">Верхний</button>' },
      attachTo: document.body,
    })
    await upper.vm.$nextTick()

    await pressEscape(viewer)

    expect(upper.emitted('close')).toHaveLength(1)
    expect(isOverlayHidden()).toBe(false)

    await upper.setProps({ visible: false })
    await pressEscape(viewer)

    expect(isOverlayHidden()).toBe(true)
    upper.unmount()
    viewer.unmount()
  })
})

describe('Viewer3D contract', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('keeps the fullscreen label, the default slot and the bottom slot across modes', async () => {
    const wrapper = mount(Viewer3D, {
      props: { fullscreenLabel: 'Просмотр скина' },
      slots: {
        default: '<div class="fake-canvas" />',
        bottom: '<button type="button" class="fake-bottom-btn">Действие</button>',
      },
      attachTo: document.body,
    })
    await wrapper.vm.$nextTick()

    expect(fullscreenPanel()?.getAttribute('aria-label')).toBe('Просмотр скина')
    expect(wrapper.find('.fake-canvas').exists()).toBe(true)
    expect(wrapper.find('.fake-bottom-btn').exists()).toBe(true)

    await clickButton(wrapper, 'Развернуть на весь экран')

    expect(document.querySelectorAll('.fake-canvas')).toHaveLength(1)
    expect(document.querySelectorAll('.fake-bottom-btn')).toHaveLength(1)
    expect(fullscreenPanel()?.querySelector('.fake-canvas')).not.toBeNull()
    expect(fullscreenPanel()?.querySelector('.fake-bottom-btn')).not.toBeNull()

    wrapper.unmount()
  })

  it('passes minZoom to the injected controls', () => {
    const holder: { zoomLevel: Ref<number> | null; zoomIn: (() => void) | null } = {
      zoomLevel: null,
      zoomIn: null,
    }
    const probe = defineComponent({
      setup(): void {
        const { zoomLevel, zoomIn } = useViewerControls()
        holder.zoomLevel = zoomLevel
        holder.zoomIn = zoomIn
      },
      render: () => h('div'),
    })

    mount(Viewer3D, {
      props: { minZoom: 9 },
      slots: { default: () => h(probe) },
      attachTo: document.body,
    })

    for (let step = 0; step < 40; step += 1) holder.zoomIn?.()

    expect(holder.zoomLevel?.value).toBe(9)
  })
})
