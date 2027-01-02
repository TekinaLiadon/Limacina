import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import SegmentedControl from '../SegmentedControl.vue'
import type { SegmentedOption } from '@/06-shared/types'

type View = 'day' | 'night' | 'auto'

const OPTIONS: SegmentedOption<View>[] = [
  { value: 'day', label: 'День' },
  { value: 'night', label: 'Ночь', count: 3 },
  { value: 'auto', label: 'Авто', tooltip: 'По системной теме' },
]

const source = readFileSync(join(process.cwd(), 'src/06-shared/components/SegmentedControl.vue'), 'utf-8')
const styleBlock = (): string => source.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const mountControl = (props: Record<string, unknown> = {}, slots: Record<string, unknown> = {}) =>
  mount(SegmentedControl, {
    props: { options: OPTIONS, modelValue: 'day', ...props },
    slots,
    attachTo: document.body,
  })

const items = (wrapper: ReturnType<typeof mountControl>): HTMLButtonElement[] =>
  wrapper.findAll('.segmented__item').map((node) => node.element as HTMLButtonElement)

const press = async (wrapper: ReturnType<typeof mountControl>, key: string): Promise<void> => {
  await wrapper.find('.segmented').trigger('keydown', { key })
}

describe('SegmentedControl pressed semantics', () => {
  it('renders a named group of buttons and marks the chosen one as pressed', () => {
    const wrapper = mountControl({ ariaLabel: 'Режим темы' })
    const root = wrapper.find('.segmented')

    expect(root.attributes('role')).toBe('group')
    expect(root.attributes('aria-label')).toBe('Режим темы')
    expect(items(wrapper).map((node) => node.textContent?.trim())).toEqual(['День', 'Ночь 3', 'Авто'])
    expect(items(wrapper).map((node) => node.getAttribute('aria-pressed'))).toEqual(['true', 'false', 'false'])
    expect(items(wrapper).every((node) => node.tagName === 'BUTTON' && node.getAttribute('type') === 'button')).toBe(true)

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('names the group by the labelledby prop', () => {
    const wrapper = mountControl({ ariaLabelledby: 'row-label' })

    expect(wrapper.find('.segmented').attributes('aria-labelledby')).toBe('row-label')

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('emits update:modelValue for a clicked option', async () => {
    const wrapper = mountControl()

    await wrapper.findAll('.segmented__item')[1]?.trigger('click')

    expect(wrapper.emitted('update:modelValue')).toEqual([['night']])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('ignores a click on a disabled option and leaves the tab order to the browser', async () => {
    const wrapper = mountControl({
      options: [{ value: 'day', label: 'День' }, { value: 'night', label: 'Ночь', disabled: true }],
    })
    const [, night] = items(wrapper)

    expect(night?.disabled).toBe(true)
    expect(items(wrapper).map((node) => node.getAttribute('tabindex'))).toEqual([null, null])

    await wrapper.findAll('.segmented__item')[1]?.trigger('click')
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('disables every option while the control is disabled', () => {
    const wrapper = mountControl({ disabled: true })

    expect(items(wrapper).every((node) => node.disabled)).toBe(true)

    wrapper.unmount()
    document.body.innerHTML = ''
  })
})

describe('SegmentedControl tab semantics', () => {
  it('renders a tablist whose tabs point at the panel', () => {
    const wrapper = mountControl({ semantics: 'tabs', ariaLabel: 'Настройки', panelId: 'panel-1' })
    const tabs = wrapper.findAll('[role="tab"]')

    expect(wrapper.find('.segmented').attributes('role')).toBe('tablist')
    expect(tabs).toHaveLength(3)
    expect(tabs.map((node) => node.attributes('aria-selected'))).toEqual(['true', 'false', 'false'])
    expect(tabs.every((node) => node.attributes('aria-controls') === 'panel-1')).toBe(true)
    expect(tabs.every((node) => node.attributes('aria-pressed') === undefined)).toBe(true)

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('keeps one tab stop and gives it to the selected tab', () => {
    const wrapper = mountControl({ semantics: 'tabs', modelValue: 'night' })

    expect(items(wrapper).map((node) => node.tabIndex)).toEqual([-1, 0, -1])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('gives the tab stop to the first option when nothing is selected', () => {
    const wrapper = mountControl({ semantics: 'tabs', modelValue: '' })

    expect(items(wrapper).map((node) => node.tabIndex)).toEqual([0, -1, -1])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('moves the tab stop to the first enabled option when the selected one is disabled', () => {
    const wrapper = mountControl({
      semantics: 'tabs',
      modelValue: 'night',
      options: [{ value: 'day', label: 'День' }, { value: 'night', label: 'Ночь', disabled: true }],
    })

    expect(items(wrapper).map((node) => node.tabIndex)).toEqual([0, -1])

    wrapper.unmount()
    document.body.innerHTML = ''
  })
})

describe('SegmentedControl keyboard', () => {
  it('keeps every enabled option as a tab stop and leaves the arrow keys alone for the pressed semantics', async () => {
    const wrapper = mountControl()

    expect(items(wrapper).map((node) => node.getAttribute('tabindex'))).toEqual([null, null, null])

    items(wrapper)[0]?.focus()
    await press(wrapper, 'ArrowRight')

    expect(document.activeElement).toBe(items(wrapper)[0])
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('moves the focus with the arrows and selects the focused option automatically', async () => {
    const wrapper = mountControl({ semantics: 'tabs' })

    items(wrapper)[0]?.focus()
    await press(wrapper, 'ArrowRight')
    expect(document.activeElement).toBe(items(wrapper)[1])
    expect(wrapper.emitted('update:modelValue')).toEqual([['night']])

    await press(wrapper, 'End')
    expect(document.activeElement).toBe(items(wrapper)[2])

    await press(wrapper, 'ArrowRight')
    expect(document.activeElement).toBe(items(wrapper)[0])

    await press(wrapper, 'Home')
    expect(document.activeElement).toBe(items(wrapper)[0])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('only moves the focus with the manual activation', async () => {
    const wrapper = mountControl({ semantics: 'tabs', activation: 'manual' })

    items(wrapper)[0]?.focus()
    await press(wrapper, 'ArrowLeft')

    expect(document.activeElement).toBe(items(wrapper)[2])
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('skips disabled options while moving the focus', async () => {
    const wrapper = mountControl({
      semantics: 'tabs',
      options: [
        { value: 'day', label: 'День' },
        { value: 'night', label: 'Ночь', disabled: true },
        { value: 'auto', label: 'Авто' },
      ],
    })

    items(wrapper)[0]?.focus()
    await press(wrapper, 'ArrowRight')

    expect(document.activeElement).toBe(items(wrapper)[2])

    wrapper.unmount()
    document.body.innerHTML = ''
  })
})

describe('SegmentedControl content', () => {
  it('shows the option count in the count badge', () => {
    const wrapper = mountControl()
    const badge = wrapper.find('.segmented__count')

    expect(badge.exists()).toBe(true)
    expect(badge.text()).toBe('3')

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('replaces the label with the scoped slot', () => {
    const wrapper = mountControl({}, {
      default: '<template #default="{ option }"><i class="probe">{{ option.value }}</i></template>',
    })

    expect(items(wrapper).map((node) => node.querySelector('.probe')?.textContent)).toEqual(['day', 'night', 'auto'])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('names an icon-only option by its ariaLabel', () => {
    const wrapper = mountControl({
      options: [{ value: 'day', label: 'День', ariaLabel: 'Тёмная тема' }],
    })

    expect(items(wrapper)[0]?.getAttribute('aria-label')).toBe('Тёмная тема')

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('shows the option tooltip and leaves the others without one', () => {
    const wrapper = mountControl()
    const bubbles = wrapper.findAll('[role="tooltip"]')

    expect(bubbles.map((node) => node.text())).toEqual(['', '', 'По системной теме'])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('builds stable option ids from the id prefix', () => {
    const wrapper = mountControl({ idPrefix: 'settings-tab' })

    expect(items(wrapper).map((node) => node.id)).toEqual(['settings-tab-day', 'settings-tab-night', 'settings-tab-auto'])

    wrapper.unmount()
    document.body.innerHTML = ''
  })

  it('keeps the option ids unique across instances without a prefix', () => {
    const first = mountControl()
    const second = mountControl()

    expect(items(first).map((node) => node.id)).not.toEqual(items(second).map((node) => node.id))

    first.unmount()
    second.unmount()
    document.body.innerHTML = ''
  })

  it('applies the compact, icon and stretch looks as BEM modifiers', () => {
    const plain = mountControl()
    expect(plain.find('.segmented').classes()).toEqual(['segmented'])
    plain.unmount()
    document.body.innerHTML = ''

    const shaped = mountControl({ variant: 'compact', stretch: true })
    expect(shaped.find('.segmented').classes()).toEqual(['segmented', 'segmented--compact', 'segmented--stretch'])
    shaped.unmount()
    document.body.innerHTML = ''

    const icons = mountControl({ variant: 'icons' })
    expect(icons.find('.segmented').classes()).toContain('segmented--icons')
    icons.unmount()
    document.body.innerHTML = ''

    const flat = mountControl({ variant: 'plain' })
    expect(flat.find('.segmented').classes()).toContain('segmented--plain')
    flat.unmount()
    document.body.innerHTML = ''
  })
})

describe('SegmentedControl style contract', () => {
  it('is built on the shared segmented mixins', () => {
    const style = styleBlock()

    expect(style).toContain('@include mixins.segmented;')
    expect(style).toContain('@include mixins.segmented-item;')
    expect(style).not.toContain('scoped')
  })

  it('restyles hover only for the inactive enabled items', () => {
    const { css } = compileString(
      "@use 'mixins' as mixins;\n.probe { @include mixins.segmented-item; }",
      { loadPaths: [join(process.cwd(), 'src/01-app/assets')] },
    )

    expect(css).toMatch(/\.probe:hover:not\(:disabled, \.probe--active\)/)
  })

  it('keeps the plain variant off the filled segmented surface', () => {
    const style = styleBlock()

    expect(style).toContain('&--plain')
    expect(style).toContain('background: transparent')
    expect(style).toContain('box-shadow: none')
    expect(style).toContain('var(--surface-light)')
    expect(style).toContain('var(--control-height-sm)')
  })
})
