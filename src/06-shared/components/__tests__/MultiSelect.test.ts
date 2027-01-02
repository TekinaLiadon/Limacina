import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import MultiSelect from '../MultiSelect.vue'
import SelectBase from '../SelectBase.vue'

const multiSelectStyle = ((): string => {
  const source = readFileSync(join(process.cwd(), 'src/06-shared/components/MultiSelect.vue'), 'utf-8')
  return source.slice(source.indexOf('<style'), source.indexOf('</style>'))
})()

const selectBaseStyle = ((): string => {
  const source = readFileSync(join(process.cwd(), 'src/06-shared/components/SelectBase.vue'), 'utf-8')
  return source.slice(source.indexOf('<style'), source.indexOf('</style>'))
})()

const colorsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const pixelToken = (name: string): number => {
  const value = colorsScss.match(new RegExp(`${name}:\\s*(\\d+)px`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в colors.scss`)
  return Number(value)
}

const options = [
  { value: 'a', title: 'Alpha' },
  { value: 'b', title: 'Beta' },
]

describe('MultiSelect', () => {
  it('opens the closed list with Space and toggles options with the keyboard', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [] } })
    const trigger = (): ReturnType<typeof wrapper.find> => wrapper.find('.select-base__value')

    const openEvent = new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true })
    trigger().element.dispatchEvent(openEvent)
    await nextTick()

    expect(wrapper.find('.select-base-options').exists()).toBe(true)
    expect(openEvent.defaultPrevented).toBe(true)

    await trigger().trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([['a']])

    await wrapper.setProps({ modelValue: ['a'] })

    await trigger().trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('update:modelValue')?.[1]).toEqual([[]])
  })
})

describe('MultiSelect contract (TC-15)', () => {
  it('shows the placeholder, the single title or the selected count', () => {
    const empty = mount(MultiSelect, { props: { options, modelValue: [] } })
    expect(empty.find('.select-base__title').text()).toBe('Не выбрано')

    const single = mount(MultiSelect, { props: { options, modelValue: ['a'] } })
    expect(single.find('.select-base__title').text()).toBe('Alpha')

    const multiple = mount(MultiSelect, { props: { options, modelValue: ['a', 'b'] } })
    expect(multiple.find('.select-base__title').text()).toContain('Выбрано')
    expect(multiple.find('.select-base__title').text()).toContain('2')
  })

  it('keeps a custom placeholder', () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [], placeholder: 'Категории' } })

    expect(wrapper.find('.select-base__title').text()).toBe('Категории')
  })

  it('emits the whole array when an option is toggled off', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: ['a'] } })

    await wrapper.find('.select-base__value').trigger('click')
    await wrapper.findAll('.select-base-options__item')[0]?.trigger('click')

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([[]])
  })

  it('forwards width and a custom maxVisible to the list', () => {
    const wrapper = mount(MultiSelect, {
      props: { options, modelValue: [], width: '240px', maxVisible: 2 },
    })
    const base = wrapper.findComponent(SelectBase)

    expect(base.props('width')).toBe('240px')
    expect(base.props('maxVisible')).toBe(2)
  })

  it('marks the empty trigger as a placeholder', () => {
    const empty = mount(MultiSelect, { props: { options, modelValue: [] } })
    expect(empty.find('.select-base').classes()).toContain('select-base--placeholder')

    const filled = mount(MultiSelect, { props: { options, modelValue: ['a'] } })
    expect(filled.find('.select-base').classes()).not.toContain('select-base--placeholder')
  })

  it('does not expose close, SelectBase is the only control that does', () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [] } })

    expect((wrapper.vm as unknown as { close?: unknown }).close).toBeUndefined()
  })
})

describe('MultiSelect list (TC-16)', () => {
  it('opens upward when openUp is set', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [], openUp: true } })

    await wrapper.find('.select-base__value').trigger('click')

    expect(wrapper.find('.select-base').classes()).toContain('select-base--up')
  })

  it('opens downward by default and closes on Escape', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [] } })
    const trigger = wrapper.find('.select-base__value')

    await trigger.trigger('click')
    expect(wrapper.find('.select-base').classes()).not.toContain('select-base--up')

    await trigger.trigger('keydown', { key: 'Escape' })
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })
})

describe('MultiSelect checkboxes and clearing (TC-17)', () => {
  it('draws an 18px checkbox with a 12px check and advances the label by 26px', () => {
    expect(multiSelectStyle).toContain('@include mixins.checkbox-box')
    expect(multiSelectStyle).toMatch(/width:\s*var\(--icon-size-sm\)/)
    expect(multiSelectStyle).toMatch(/height:\s*var\(--icon-size-sm\)/)
    expect(selectBaseStyle).toMatch(/gap:\s*var\(--space-8\)/)
    expect(pixelToken('--checkbox-size')).toBe(18)
    expect(pixelToken('--icon-size-sm')).toBe(12)
    expect(pixelToken('--checkbox-size') + pixelToken('--space-8')).toBe(26)
  })

  it('renders the option-leading checkbox in every row and fills only the selected ones', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: ['b'] } })

    await wrapper.find('.select-base__value').trigger('click')

    const rows = wrapper.findAll('.select-base-options__item')
    const checks = wrapper.findAll('.multi-select__check')

    expect(checks).toHaveLength(2)
    expect(rows[0]?.attributes('aria-selected')).toBe('false')
    expect(checks[0]?.classes()).not.toContain('multi-select__check--selected')
    expect(checks[0]?.find('svg').exists()).toBe(false)
    expect(rows[1]?.attributes('aria-selected')).toBe('true')
    expect(checks[1]?.classes()).toContain('multi-select__check--selected')
    expect(checks[1]?.find('svg').exists()).toBe(true)
  })

  it('shows the clear button only for a clearable, non-empty, enabled list', () => {
    const plain = mount(MultiSelect, { props: { options, modelValue: ['a'] } })
    expect(plain.find('.multi-select__clear').exists()).toBe(false)

    const clearable = mount(MultiSelect, { props: { options, modelValue: ['a'], clearable: true } })
    expect(clearable.find('.multi-select__clear').exists()).toBe(true)

    const empty = mount(MultiSelect, { props: { options, modelValue: [], clearable: true } })
    expect(empty.find('.multi-select__clear').exists()).toBe(false)

    const disabled = mount(MultiSelect, { props: { options, modelValue: ['a'], clearable: true, disabled: true } })
    expect(disabled.find('.multi-select__clear').exists()).toBe(false)
  })

  it('keeps the clear button outside the combobox trigger', () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: ['a'], clearable: true } })

    expect(wrapper.find('.select-base .multi-select__clear').exists()).toBe(true)
    expect(wrapper.find('[role="combobox"] .multi-select__clear').exists()).toBe(false)
    expect(wrapper.find('[role="combobox"] button').exists()).toBe(false)
  })

  it('leaves the list closed when the clear button is clicked', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: ['a', 'b'], clearable: true } })

    await wrapper.find('.multi-select__clear').trigger('click')

    expect(wrapper.find('.select-base-options').exists()).toBe(false)
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([[]])
  })

  it('names the clear button Очистить and drops the whole selection', async () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: ['a', 'b'], clearable: true } })
    const button = wrapper.find('.multi-select__clear')

    expect(button.attributes('aria-label')).toBe('Очистить')

    await button.trigger('click')
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([[]])
  })

  it('keeps the selected indicator on the accent token', () => {
    expect(multiSelectStyle).toContain('var(--login-accent)')
  })
})

describe('MultiSelect field (label, hint, invalid)', () => {
  it('renders the label element and names the trigger through aria-labelledby', () => {
    const wrapper = mount(MultiSelect, {
      props: { options, modelValue: [], label: 'Категории' },
    })
    const label = wrapper.get('label.multi-select__label')
    const trigger = wrapper.get('.select-base__value')

    expect(label.text()).toBe('Категории')
    expect(trigger.attributes('aria-labelledby')).toBe(label.attributes('id'))
  })

  it('renders the hint and describes the trigger by it', () => {
    const wrapper = mount(MultiSelect, {
      props: { options, modelValue: [], hint: 'Выберите одну или несколько' },
    })
    const hint = wrapper.get('p.multi-select__hint')
    const trigger = wrapper.get('.select-base__value')

    expect(hint.text()).toBe('Выберите одну или несколько')
    expect(trigger.attributes('aria-describedby')).toBe(hint.attributes('id'))
    expect(hint.classes()).not.toContain('multi-select__hint--error')
    expect(trigger.attributes('aria-invalid')).toBeUndefined()
  })

  it('marks the control invalid and colors the hint with the error tone', () => {
    const wrapper = mount(MultiSelect, {
      props: { options, modelValue: [], invalid: true, hint: 'Нужно выбрать' },
    })
    const trigger = wrapper.get('.select-base__value')
    const hint = wrapper.get('p.multi-select__hint')

    expect(wrapper.get('.multi-select').classes()).toContain('multi-select--invalid')
    expect(wrapper.get('.select-base').classes()).toContain('select-base--invalid')
    expect(trigger.attributes('aria-invalid')).toBe('true')
    expect(hint.classes()).toContain('multi-select__hint--error')
  })

  it('keeps consumer classes on the SelectBase element', () => {
    const wrapper = mount(MultiSelect, {
      props: { options, modelValue: [], label: 'Категории' },
      attrs: { class: 'form__multi' },
    })

    expect(wrapper.get('.select-base').classes()).toContain('form__multi')
    expect(wrapper.get('.multi-select').classes()).not.toContain('form__multi')
  })
})


describe('MultiSelect field layout', () => {
  it('keeps inline-size containment off the root so a flex row does not collapse it to zero width', () => {
    expect(multiSelectStyle).not.toContain('container-type')
  })

  it('dissolves the bare wrapper so consumer classes size the select directly', () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [] } })

    expect(wrapper.get('.multi-select').classes()).toContain('multi-select--bare')
    expect(multiSelectStyle).toMatch(/&--bare\s*\{[^}]*display:\s*contents/)
    expect(multiSelectStyle).toMatch(/&--bare\s*>\s*&__field\s*\{[^}]*display:\s*contents/)

    wrapper.unmount()
  })

  it('keeps a labeled field wrapped and wraps the control under the label when narrow', () => {
    const wrapper = mount(MultiSelect, { props: { options, modelValue: [], label: 'Категории' } })

    expect(wrapper.get('.multi-select').classes()).not.toContain('multi-select--bare')
    expect(wrapper.get('.multi-select').classes()).toContain('multi-select--labeled')
    expect(multiSelectStyle).toMatch(/&--labeled\s*>\s*&__field\s*\{[^}]*flex-flow:\s*row wrap/)

    wrapper.unmount()
  })
})
