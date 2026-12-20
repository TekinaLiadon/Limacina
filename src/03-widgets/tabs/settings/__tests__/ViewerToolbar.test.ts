import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { mount, type VueWrapper } from '@vue/test-utils'
import type { ViewerControls } from '@/06-shared'
import ViewerToolbar from '../ViewerToolbar.vue'
import ToolIconButton from '../ToolIconButton.vue'
import { ELEVATION_MAX, ELEVATION_MIN, provideViewerControls } from '../viewerControls'

interface ToolbarOptions {
  minZoom?: number
  fitDistance?: number
  zoomLevel?: number
  rotationX?: number
  autoRotate?: boolean
  fullscreen?: boolean
}

interface ToolbarHarness {
  wrapper: VueWrapper
  controls: ViewerControls
}

const mountToolbar = (options: ToolbarOptions = {}): ToolbarHarness => {
  let controls: ViewerControls | null = null
  const host = defineComponent({
    setup() {
      const provided = provideViewerControls(() => options.minZoom ?? 5)
      controls = provided
      provided.fitDistance.value = options.fitDistance ?? 22
      provided.zoomLevel.value = options.zoomLevel ?? 22
      provided.rotationX.value = options.rotationX ?? 13
      provided.autoRotate.value = options.autoRotate ?? false
      return () => h(ViewerToolbar, { fullscreen: options.fullscreen ?? false })
    },
  })
  const wrapper = mount(host)
  if (controls === null) throw new Error('Контролы вьюера не предоставлены')
  return { wrapper, controls }
}

const findButton = (wrapper: VueWrapper, label: string): ReturnType<VueWrapper['find']> => {
  const button = wrapper.findAll('button').find((node) => node.attributes('aria-label') === label)
  if (!button) throw new Error(`Не найдена кнопка «${label}»`)
  return button
}

const labels = (wrapper: VueWrapper, selector: string): (string | undefined)[] =>
  wrapper.findAll(`${selector} button`).map((node) => node.attributes('aria-label'))

const mountPanel = (): VueWrapper => mountToolbar().wrapper

describe('ViewerToolbar zoom pill', () => {
  it('orders the zoom controls as minus, percent and plus', () => {
    const wrapper = mountPanel()

    expect(wrapper.find('.viewer-3d__pill').exists()).toBe(true)
    expect(labels(wrapper, '.viewer-3d__pill')).toEqual([
      'Отдалить',
      'Сбросить масштаб',
      'Приблизить',
    ])
  })

  it('marks every pill button with the pill button class', () => {
    const wrapper = mountPanel()
    const buttons = wrapper.findAll('.viewer-3d__pill button')

    expect(buttons).toHaveLength(3)
    buttons.forEach((node) => {
      expect(node.classes()).toContain('viewer-3d__pill-button')
    })
  })

  it('shows the zoom percent of the controls', () => {
    const { wrapper } = mountToolbar({ fitDistance: 22, zoomLevel: 11 })

    expect(findButton(wrapper, 'Сбросить масштаб').text()).toBe('200%')
  })

  it('resets the zoom from the percent button', async () => {
    const { wrapper, controls } = mountToolbar({ fitDistance: 22, zoomLevel: 11 })
    const resetZoom = vi.spyOn(controls, 'resetZoom')

    await findButton(wrapper, 'Сбросить масштаб').trigger('click')

    expect(resetZoom).toHaveBeenCalledTimes(1)
    expect(findButton(wrapper, 'Сбросить масштаб').text()).toBe('100%')
  })

  it('keeps the percent reachable from the keyboard', () => {
    const wrapper = mountPanel()
    const percent = findButton(wrapper, 'Сбросить масштаб')

    expect(percent.element).toBeInstanceOf(HTMLButtonElement)
    expect(percent.attributes('tabindex')).toBeUndefined()
  })

  it('disables zooming in at the minimum zoom level', () => {
    const { wrapper } = mountToolbar({ minZoom: 5, fitDistance: 22, zoomLevel: 5 })

    expect(findButton(wrapper, 'Приблизить').attributes('disabled')).toBeDefined()
    expect(findButton(wrapper, 'Отдалить').attributes('disabled')).toBeUndefined()
  })

  it('disables zooming out at the minimum percent', () => {
    const { wrapper } = mountToolbar({ minZoom: 5, fitDistance: 22, zoomLevel: 220 })

    expect(findButton(wrapper, 'Сбросить масштаб').text()).toBe('10%')
    expect(findButton(wrapper, 'Отдалить').attributes('disabled')).toBeDefined()
    expect(findButton(wrapper, 'Приблизить').attributes('disabled')).toBeUndefined()
  })

  it('keeps both zoom buttons enabled between the bounds', () => {
    const { wrapper } = mountToolbar({ minZoom: 5, fitDistance: 22, zoomLevel: 11 })

    expect(findButton(wrapper, 'Приблизить').attributes('disabled')).toBeUndefined()
    expect(findButton(wrapper, 'Отдалить').attributes('disabled')).toBeUndefined()
  })

  it('zooms in and out through the controls', async () => {
    const { wrapper, controls } = mountToolbar({ fitDistance: 22, zoomLevel: 22 })

    await findButton(wrapper, 'Приблизить').trigger('click')
    const zoomedIn = controls.zoomLevel.value
    expect(zoomedIn).toBeLessThan(22)

    await findButton(wrapper, 'Отдалить').trigger('click')
    expect(controls.zoomLevel.value).toBeGreaterThan(zoomedIn)
  })
})

describe('ViewerToolbar tool panel', () => {
  it('renders the seven tools in order', () => {
    const wrapper = mountPanel()

    expect(wrapper.find('.viewer-3d__panel').exists()).toBe(true)
    expect(labels(wrapper, '.viewer-3d__panel')).toEqual([
      'Повернуть влево',
      'Повернуть вправо',
      'Повернуть вверх',
      'Повернуть вниз',
      'Автоповорот',
      'Сбросить вид',
      'Развернуть на весь экран',
    ])
  })

  it('is a labelled toolbar', () => {
    const panel = mountPanel().find('.viewer-3d__panel')

    expect(panel.attributes('role')).toBe('toolbar')
    expect(panel.attributes('aria-label')).toBe('Управление просмотром')
  })

  it('marks every panel button with the panel button class', () => {
    const wrapper = mountPanel()
    const buttons = wrapper.findAll('.viewer-3d__panel button')

    expect(buttons).toHaveLength(7)
    buttons.forEach((node) => {
      expect(node.classes()).toContain('viewer-3d__panel-button')
    })
  })

  it('describes every tool with its accessible name', () => {
    const wrapper = mountPanel()
    const tools = wrapper.findAll('.viewer-3d__panel button')

    expect(tools).toHaveLength(7)
    tools.forEach((tool) => {
      const label = tool.attributes('aria-label')
      const describedBy = tool.element.closest('.tooltip')?.getAttribute('aria-describedby') ?? ''
      const bubble = describedBy === '' ? null : wrapper.find(`#${describedBy}`)
      expect(bubble?.text()).toBe(label)
    })
  })

  it('toggles auto rotation and reflects it with aria-pressed', async () => {
    const { wrapper, controls } = mountToolbar({ autoRotate: false })
    const toggle = findButton(wrapper, 'Автоповорот')

    expect(toggle.attributes('aria-pressed')).toBe('false')

    await toggle.trigger('click')

    expect(controls.autoRotate.value).toBe(true)
    const pressed = findButton(wrapper, 'Автоповорот')
    expect(pressed.attributes('aria-pressed')).toBe('true')
    expect(pressed.classes().some((name) => name.endsWith('--active'))).toBe(true)
  })

  it('disables the tilt tools at the elevation bounds', () => {
    const top = mountToolbar({ rotationX: ELEVATION_MAX })
    expect(findButton(top.wrapper, 'Повернуть вверх').attributes('disabled')).toBeDefined()
    expect(findButton(top.wrapper, 'Повернуть вниз').attributes('disabled')).toBeUndefined()

    const bottom = mountToolbar({ rotationX: ELEVATION_MIN })
    expect(findButton(bottom.wrapper, 'Повернуть вниз').attributes('disabled')).toBeDefined()
    expect(findButton(bottom.wrapper, 'Повернуть вверх').attributes('disabled')).toBeUndefined()
  })

  it('wires every tool to its control', async () => {
    const { wrapper, controls } = mountToolbar()
    controls.rotationY.value = 0
    controls.rotationX.value = 13

    await findButton(wrapper, 'Повернуть влево').trigger('click')
    expect(controls.rotationY.value).not.toBe(0)

    await findButton(wrapper, 'Повернуть вправо').trigger('click')
    expect(controls.rotationY.value).toBe(0)

    await findButton(wrapper, 'Повернуть вверх').trigger('click')
    expect(controls.rotationX.value).toBeGreaterThan(13)

    await findButton(wrapper, 'Повернуть вниз').trigger('click')
    expect(controls.rotationX.value).toBe(13)

    controls.rotationY.value = 90
    controls.rotationX.value = 0
    controls.zoomLevel.value = 10
    await findButton(wrapper, 'Сбросить вид').trigger('click')
    expect(controls.zoomLevel.value).toBe(controls.fitDistance.value)
    expect(controls.rotationY.value).toBe(0)
    expect(controls.rotationX.value).toBe(13)
  })

  it('emits the fullscreen request from the fullscreen tool', async () => {
    const { wrapper } = mountToolbar()

    await findButton(wrapper, 'Развернуть на весь экран').trigger('click')

    expect(wrapper.findComponent(ViewerToolbar).emitted('toggle-fullscreen')).toHaveLength(1)
  })

  it('feeds every tool through the ToolIconButton icon registry', () => {
    const wrapper = mountPanel()
    const icons = wrapper.findAllComponents(ToolIconButton).map((button) => button.props('icon'))

    expect(icons).toEqual([
      'minus',
      'plus',
      'rotate-left',
      'rotate-right',
      'rotate-up',
      'rotate-down',
      'auto-rotate',
      'reset-view',
      'fullscreen',
    ])
  })

  it('uses the collapse icon while fullscreen', () => {
    const { wrapper } = mountToolbar({ fullscreen: true })
    const icons = wrapper.findAllComponents(ToolIconButton).map((button) => button.props('icon'))

    expect(icons).toContain('collapse')
    expect(icons).not.toContain('fullscreen')
  })

  it('renders the glyph of every tool', () => {
    const wrapper = mountPanel()

    wrapper.findAll('.viewer-3d__panel button').forEach((tool) => {
      expect(tool.find('svg').exists()).toBe(true)
    })
  })

  it('labels the fullscreen tool as collapse while fullscreen', () => {
    const { wrapper } = mountToolbar({ fullscreen: true })

    expect(findButton(wrapper, 'Свернуть просмотр')).toBeDefined()
  })
})
