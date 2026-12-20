import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import ToolIconButton from '../ToolIconButton.vue'

const source = readFileSync(
  join(process.cwd(), 'src/03-widgets/tabs/settings/ToolIconButton.vue'),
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
]

const mountButton = (props: Record<string, unknown> = {}, attrs: Record<string, unknown> = {}) =>
  mount(ToolIconButton, {
    props: { label: 'Кнопка', ...props },
    attrs,
  })

const button = (wrapper: VueWrapper) => wrapper.get('button.tool-icon-button')

describe('ToolIconButton', () => {
  it('exposes the label as the accessible name and repeats it in the styled tooltip', () => {
    const wrapper = mountButton({ label: 'Ускорить анимацию' })
    const describedBy = wrapper.attributes('aria-describedby') ?? ''

    expect(button(wrapper).attributes('aria-label')).toBe('Ускорить анимацию')
    expect(wrapper.get(`[id="${describedBy}"]`).text()).toBe('Ускорить анимацию')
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
    const wrapper = mount(ToolIconButton, {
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

  it('takes the default 32 size from the tool-button mixin', () => {
    expect(source).toMatch(/@include\s+mixins\.tool-button/)
  })

  it('leaves the icon of the default size to the 16px tool-button mixin', () => {
    expect(button(mountButton()).classes()).not.toContain('tool-icon-button--32')
    expect(button(mountButton()).classes()).not.toContain('tool-icon-button--36')
  })

  it('applies the viewer size modifiers only when size is passed', () => {
    expect(button(mountButton({ size: 32 })).classes()).toContain('tool-icon-button--32')
    expect(button(mountButton({ size: 36 })).classes()).toContain('tool-icon-button--36')
  })

  it('keeps the 16px icon rule of the mixin untouched for CpmAnimationPanel', () => {
    const mixins = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')
    const block = mixins.slice(mixins.indexOf('@mixin tool-button'))

    expect(block).toContain('width: 16px')
    expect(block).toContain('height: 16px')
  })
})
