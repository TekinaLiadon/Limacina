import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import IconButton from '../IconButton.vue'

const source = readFileSync(
  join(process.cwd(), 'src/06-shared/components/IconButton.vue'),
  'utf-8',
)

const REGISTRY_ICONS = [
  'plus',
  'minus',
  'rotate-left',
  'rotate-right',
  'rotate-up',
  'rotate-down',
  'auto-rotate',
  'reset-view',
  'fullscreen',
  'collapse',
] as const

const mountButton = (props: Record<string, unknown> = {}, attrs: Record<string, unknown> = {}) =>
  mount(IconButton, {
    props: { label: 'Кнопка', ...props },
    attrs,
  })

const button = (wrapper: VueWrapper) => wrapper.get('button.icon-button')

describe('IconButton', () => {
  it('exposes the label as the accessible name and repeats it in the styled tooltip', () => {
    const wrapper = mountButton({ label: 'Ускорить анимацию' })
    const describedBy = wrapper.attributes('aria-describedby') ?? ''

    expect(button(wrapper).attributes('aria-label')).toBe('Ускорить анимацию')
    expect(wrapper.get(`[id="${describedBy}"]`).text()).toBe('Ускорить анимацию')
  })

  it('accepts a custom tooltip text and hides the tooltip with an empty string', () => {
    const custom = mountButton({ label: 'Сбросить вид', tooltip: 'Вернуть камеру' })
    const describedBy = custom.attributes('aria-describedby') ?? ''

    expect(button(custom).attributes('aria-label')).toBe('Сбросить вид')
    expect(custom.get(`[id="${describedBy}"]`).text()).toBe('Вернуть камеру')

    const quiet = mountButton({ label: 'Свернуть окно', tooltip: '' })
    const quietDescribedBy = quiet.attributes('aria-describedby') ?? ''

    expect(button(quiet).attributes('aria-label')).toBe('Свернуть окно')
    expect(quiet.get(`[id="${quietDescribedBy}"]`).text()).toBe('')
  })

  it('drops the native title so the label is not announced twice', () => {
    expect(button(mountButton({ label: 'Сбросить вид' })).attributes('title')).toBeUndefined()
  })

  it.each(REGISTRY_ICONS)('draws the %s icon through the shared Icon', (icon) => {
    const svg = button(mountButton({ icon })).get('svg.icon')

    expect(svg.element.children.length).toBeGreaterThan(0)
  })

  it('draws a distinct glyph for each registry icon', () => {
    const markup = REGISTRY_ICONS.map((icon) => button(mountButton({ icon })).get('svg').html())

    expect(new Set(markup).size).toBe(markup.length)
  })

  it('renders the icon passed through the default slot', () => {
    const wrapper = mount(IconButton, {
      props: { label: 'Повторять анимацию' },
      slots: { default: '<span class="custom-icon" />' },
    })

    expect(button(wrapper).find('.custom-icon').exists()).toBe(true)
  })

  it('emits click on press', async () => {
    const wrapper = mountButton()

    await button(wrapper).trigger('click')

    expect(wrapper.emitted('click')).toHaveLength(1)
  })

  it('passes disabled to the button', () => {
    expect(button(mountButton({ disabled: true })).attributes('disabled')).toBeDefined()
  })

  it('lands the consumer class and the pressed state on the button, not on the tooltip wrapper', () => {
    const wrapper = mountButton({ label: 'Автоповорот' }, { class: 'viewer-3d__panel-button', 'aria-pressed': 'true' })

    expect(button(wrapper).classes()).toContain('viewer-3d__panel-button')
    expect(button(wrapper).attributes('aria-pressed')).toBe('true')
    expect(wrapper.attributes('aria-pressed')).toBeUndefined()
  })

  it('defaults to the 32 size and applies the 24 and 36 modifiers', () => {
    expect(button(mountButton()).classes()).toContain('icon-button--32')
    expect(button(mountButton({ size: 24 })).classes()).toContain('icon-button--24')
    expect(button(mountButton({ size: 32 })).classes()).toContain('icon-button--32')
    expect(button(mountButton({ size: 36 })).classes()).toContain('icon-button--36')
  })
})

describe('IconButton style contract', () => {
  it('builds on the shared tool-button mixin', () => {
    expect(source).toContain('@include mixins.tool-button')
    expect(source).not.toContain('scoped')
  })

  it('keeps the accessible name and the click emit in the source', () => {
    expect(source).toContain(':aria-label="props.label"')
    expect(source).toContain('defineEmits<{')
    expect(source).toContain('click: []')
    expect(source).toContain("emit('click')")
  })

  it('sizes the three frames and their glyphs from tokens', () => {
    expect(source).toContain('&--24')
    expect(source).toContain('&--32')
    expect(source).toContain('&--36')
    expect(source).toContain('var(--space-24)')
    expect(source).toContain('var(--control-height-sm)')
    expect(source).toContain('calc(var(--control-height) - var(--space-4))')
    expect(source).toContain('var(--icon-size-sm)')
    expect(source).toContain('var(--icon-size-md)')
    expect(source).toContain('var(--icon-size)')
  })

  it('paints the pressed state through the accent pair', () => {
    expect(source).toContain("&[aria-pressed='true']")
    expect(source).toContain('var(--accent-active-bg)')
    expect(source).toContain('var(--accent-text)')
    expect(source).toContain('var(--elevation-inset)')
  })
})
