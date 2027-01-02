import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'
import { h, nextTick } from 'vue'
import { mount, type VueWrapper } from '@vue/test-utils'
import type { DropdownOption } from '@/06-shared/types'
import { stubScrollIntoView } from '@/test-support/dom'
import SelectBase from '../SelectBase.vue'

const scrollIntoView = stubScrollIntoView()

afterAll((): void => {
  scrollIntoView.restore()
})

const options = [
  { value: 'a', title: 'Alpha' },
  { value: 'b', title: 'Beta' },
]

const mountSelect = (disabled = false): VueWrapper =>
  mount(SelectBase, {
    props: {
      options,
      title: 'Pick one',
      isSelected: (value: string): boolean => value === 'a',
      disabled,
    },
  })

const pressKey = async (wrapper: VueWrapper, key: string): Promise<KeyboardEvent> => {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
  wrapper.find('.select-base__value').element.dispatchEvent(event)
  await nextTick()
  return event
}

describe('SelectBase', () => {
  it.each(['Enter', ' '])('opens the closed dropdown on %s and prevents the default action', async (key) => {
    const wrapper = mountSelect()
    expect(wrapper.find('.select-base-options').exists()).toBe(false)

    const event = await pressKey(wrapper, key)

    expect(wrapper.find('.select-base-options').exists()).toBe(true)
    expect(event.defaultPrevented).toBe(true)
  })

  it('does not open the closed dropdown on Enter while disabled', async () => {
    const wrapper = mountSelect(true)

    const event = await pressKey(wrapper, 'Enter')

    expect(wrapper.find('.select-base-options').exists()).toBe(false)
    expect(event.defaultPrevented).toBe(false)
  })

  it('keeps the open-state keyboard behavior: arrows move, Enter selects, Escape closes', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options__item--active').text()).toBe('Beta')

    await pressKey(wrapper, 'Enter')
    expect(wrapper.emitted('select')).toEqual([['b']])

    const escapeEvent = await pressKey(wrapper, 'Escape')
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
    expect(escapeEvent.defaultPrevented).toBe(true)
  })

  it('selects the active option with Space while open', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    await pressKey(wrapper, ' ')

    expect(wrapper.emitted('select')).toEqual([['a']])
  })

  it('closes the open panel when focus leaves the root', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    const outside = document.createElement('button')
    document.body.appendChild(outside)
    wrapper.find('.select-base__value').element.dispatchEvent(
      new FocusEvent('focusout', { relatedTarget: outside, bubbles: true }),
    )
    await nextTick()

    expect(wrapper.find('.select-base-options').exists()).toBe(false)
    outside.remove()
  })

  it('keeps the panel open on focusout without a related target', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    wrapper.find('.select-base__value').element.dispatchEvent(
      new FocusEvent('focusout', { bubbles: true }),
    )
    await nextTick()

    expect(wrapper.find('.select-base-options').exists()).toBe(true)
  })

  it('prevents the mousedown focus shift on an option so the click still selects', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    const [, option] = wrapper.findAll('.select-base-options__item')
    expect(option).toBeDefined()

    const mousedown = new MouseEvent('mousedown', { bubbles: true, cancelable: true })
    option?.element.dispatchEvent(mousedown)
    await nextTick()

    expect(mousedown.defaultPrevented).toBe(true)
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    await option?.trigger('click')
    expect(wrapper.emitted('select')).toEqual([['b']])
  })

  it('scrolls the active option into view when arrow navigation moves it', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    scrollIntoView.reset()
    await pressKey(wrapper, 'ArrowDown')

    const items = wrapper.findAll('.select-base-options__item')
    expect(scrollIntoView.calls).toEqual([items[1]?.element])
  })

  it('names the listbox with the trigger title', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')

    expect(wrapper.find('.select-base-options').attributes('aria-label')).toBe('Pick one')
  })

  it('exposes the trigger as a combobox that controls the listbox only while it is shown', async () => {
    const wrapper = mountSelect()
    const trigger = wrapper.find('.select-base__value')
    expect(trigger.attributes('role')).toBe('combobox')
    expect(trigger.attributes('aria-controls')).toBeUndefined()

    await pressKey(wrapper, 'ArrowDown')

    const listboxId = wrapper.find('[role="listbox"]').attributes('id')
    expect(wrapper.find('.select-base__value').attributes('aria-controls')).toBe(listboxId)
    expect(wrapper.find('.select-base__value').attributes('aria-activedescendant')).toBe(`${listboxId}-opt-0`)
  })

  it('announces the active option through aria-activedescendant while navigating', async () => {
    const wrapper = mountSelect()

    await pressKey(wrapper, 'ArrowDown')
    await pressKey(wrapper, 'ArrowDown')

    const listboxId = wrapper.find('[role="listbox"]').attributes('id')
    expect(wrapper.find('.select-base__value').attributes('aria-activedescendant')).toBe(`${listboxId}-opt-1`)
  })
})

const fiveOptions = [
  { value: 'a', title: 'Alpha' },
  { value: 'b', title: 'Beta' },
  { value: 'c', title: 'Gamma' },
  { value: 'd', title: 'Delta' },
  { value: 'e', title: 'Epsilon' },
]

const selectBaseStyle = ((): string => {
  const source = readFileSync(join(process.cwd(), 'src/06-shared/components/SelectBase.vue'), 'utf-8')
  return source.slice(source.indexOf('<style'), source.indexOf('</style>'))
})()

const colorsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
const defaultThemeScss = readFileSync(join(process.cwd(), 'src/01-app/assets/themes/default-dark.scss'), 'utf-8')

const pixelToken = (name: string): number => {
  const value = colorsScss.match(new RegExp(`${name}:\\s*(\\d+)px`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в colors.scss`)
  return Number(value)
}

const themeToken = (name: string): number => {
  const value = defaultThemeScss.match(new RegExp(`${name}:\\s*(\\d+)px`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в теме default-dark`)
  return Number(value)
}

describe('SelectBase contract (TC-15)', () => {
  it('exposes close and closes the open list through it', async () => {
    const wrapper = mountSelect()
    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    const exposed = wrapper.vm as unknown as { close: () => void }
    exposed.close()

    await nextTick()
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })

  it('renders the trailing, trigger-overlay and option-leading slots', async () => {
    const wrapper = mount(SelectBase, {
      props: { options, title: 'Pick' },
      slots: {
        trailing: '<span class="trailing-content">tail</span>',
        'trigger-overlay': '<span class="overlay-content">overlay</span>',
        'option-leading': (slotProps: { option: DropdownOption }) =>
          h('span', { class: 'leading-content' }, slotProps.option.title),
      },
    })

    expect(wrapper.find('.select-base__value .trailing-content').exists()).toBe(true)
    expect(wrapper.find('.select-base > .overlay-content').exists()).toBe(true)
    expect(wrapper.find('[role="combobox"] .overlay-content').exists()).toBe(false)
    expect(wrapper.find('.leading-content').exists()).toBe(false)

    await pressKey(wrapper, 'ArrowDown')

    expect(wrapper.findAll('.leading-content').map((node) => node.text())).toEqual(['Alpha', 'Beta'])
  })

  it('marks the open state with a BEM modifier', async () => {
    const wrapper = mount(SelectBase, { props: { options, title: 'Pick' } })
    const root = (): ReturnType<typeof wrapper.find> => wrapper.find('.select-base')

    expect(root().classes()).not.toContain('select-base--shown')

    await wrapper.find('.select-base__value').trigger('click')
    expect(root().classes()).toContain('select-base--shown')

    await pressKey(wrapper, 'Escape')
    expect(root().classes()).not.toContain('select-base--shown')
  })

  it('keeps the declared props and the class names the widgets rely on', async () => {
    const wrapper = mount(SelectBase, {
      props: {
        options,
        title: 'Pick',
        width: '240px',
        ariaLabelledby: 'field-label',
        disabled: true,
        openUp: true,
      },
    })
    const trigger = wrapper.find('.select-base__value')

    expect(wrapper.props('maxVisible')).toBe(3)
    expect(wrapper.find('.select-base').attributes('style')).toContain('width: 240px')
    expect(trigger.attributes('aria-labelledby')).toBe('field-label')
    expect(trigger.attributes('aria-disabled')).toBe('true')
    expect(wrapper.find('.select-base').classes()).toContain('select-base--up')
    expect(wrapper.find('.select-base').classes()).toContain('select-base--disabled')

    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })
})

describe('SelectBase list (TC-16)', () => {
  const originalOffsetHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight')
  const originalInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight')

  beforeAll((): void => {
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', { configurable: true, get: (): number => 36 })
    vi.spyOn(window, 'getComputedStyle').mockImplementation(
      (): CSSStyleDeclaration =>
        ({ paddingTop: '4px', paddingBottom: '4px', rowGap: '0px' }) as CSSStyleDeclaration,
    )
  })

  afterAll((): void => {
    if (originalOffsetHeight) Object.defineProperty(HTMLElement.prototype, 'offsetHeight', originalOffsetHeight)
    if (originalInnerHeight) Object.defineProperty(window, 'innerHeight', originalInnerHeight)
    vi.restoreAllMocks()
  })

  it('renders every row as an option that mirrors the selection', async () => {
    const wrapper = mountSelect()
    await pressKey(wrapper, 'ArrowDown')

    const rows = wrapper.findAll('.select-base-options__item')
    expect(rows.map((row) => row.attributes('role'))).toEqual(['option', 'option'])
    expect(rows.map((row) => row.attributes('aria-selected'))).toEqual(['true', 'false'])
  })

  it('closes the open panel on a click outside the root', async () => {
    const wrapper = mountSelect()
    await pressKey(wrapper, 'ArrowDown')
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    const outside = document.createElement('button')
    document.body.appendChild(outside)
    outside.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await nextTick()

    expect(wrapper.find('.select-base-options').exists()).toBe(false)
    outside.remove()
  })

  it('opens downward by default and upward when openUp is set', async () => {
    const down = mountSelect()
    await pressKey(down, 'ArrowDown')
    expect(down.find('.select-base-options').exists()).toBe(true)
    expect(down.find('.select-base').classes()).not.toContain('select-base--up')

    const up = mount(SelectBase, { props: { options, title: 'Pick', openUp: true } })
    await pressKey(up, 'ArrowDown')
    expect(up.find('.select-base').classes()).toContain('select-base--up')
  })

  it('shows no more than three 36px rows plus the 8px panel padding by default', async () => {
    const wrapper = mount(SelectBase, { props: { options: fiveOptions, title: 'Pick' } })
    await pressKey(wrapper, 'ArrowDown')

    expect(wrapper.find('.select-base-options').attributes('style')).toContain('max-height: 116px')
  })

  it('honours a custom maxVisible', async () => {
    const wrapper = mount(SelectBase, { props: { options: fiveOptions, title: 'Pick', maxVisible: 2 } })
    await pressKey(wrapper, 'ArrowDown')

    expect(wrapper.find('.select-base-options').attributes('style')).toContain('max-height: 80px')
  })

  it('flips the list upward when there is no room below', async () => {
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 800 })
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(
      (): DOMRect =>
        ({
          top: 700,
          bottom: 780,
          left: 0,
          right: 300,
          width: 300,
          height: 80,
          x: 0,
          y: 700,
          toJSON: (): DOMRect => ({}) as DOMRect,
        }) as DOMRect,
    )
    const wrapper = mount(SelectBase, { props: { options: fiveOptions, title: 'Pick' } })

    await pressKey(wrapper, 'ArrowDown')

    expect(wrapper.find('.select-base').classes()).toContain('select-base--up')
  })
})

describe('SelectBase style (TC-16)', () => {
  it('sizes the trigger at the control height and an option row as control-height minus space-4', () => {
    expect(selectBaseStyle).toContain('height: var(--control-height)')
    expect(selectBaseStyle).toContain('calc(var(--control-height) - var(--space-4))')
    expect(pixelToken('--control-height') - pixelToken('--space-4')).toBe(36)
  })

  it('rounds the panel and the trigger corners on the opening side', () => {
    expect(selectBaseStyle).toContain('border-radius: 0 0 var(--radius-input) var(--radius-input)')
    expect(selectBaseStyle).toContain('border-radius: var(--radius-input) var(--radius-input) 0 0')
    expect(themeToken('--radius-input')).toBe(6)
  })

  it('paints the panel with the form background and the raised shadow', () => {
    expect(selectBaseStyle).toContain('var(--login-bg-form)')
    expect(selectBaseStyle).toContain('var(--elevation-raised)')
  })

  it('rings the trigger subtly at rest and strongly on hover, focus and open', () => {
    expect(selectBaseStyle).toContain('var(--border-subtle)')
    expect(selectBaseStyle).toContain('var(--border-strong)')
  })

  it('highlights an option row with surface-hover', () => {
    expect(selectBaseStyle).toContain('var(--surface-hover)')
  })

  it('marks the trigger invalid and described by the hint when asked', () => {
    const valid = mountSelect()
    expect(valid.get('.select-base__value').attributes('aria-invalid')).toBeUndefined()
    expect(valid.get('.select-base__value').attributes('aria-describedby')).toBeUndefined()

    const invalid = mount(SelectBase, {
      props: {
        options,
        title: 'Pick one',
        invalid: true,
        ariaDescribedby: 'field-hint',
      },
    })

    expect(invalid.get('.select-base').classes()).toContain('select-base--invalid')
    expect(invalid.get('.select-base__value').attributes('aria-invalid')).toBe('true')
    expect(invalid.get('.select-base__value').attributes('aria-describedby')).toBe('field-hint')
  })

  it('paints the invalid trigger with the error ring and the full error ring', () => {
    expect(selectBaseStyle).toContain('var(--error-border)')
    expect(selectBaseStyle).toContain('inset 0 0 0 2px var(--error)')
    expect(selectBaseStyle).not.toContain('inset 0 -2px 0')
  })
})
