import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import Dropdown from '../Dropdown.vue'
import SelectBase from '../SelectBase.vue'

const options = [
  { value: 'a', title: 'Alpha' },
  { value: 'b', title: 'Beta' },
]

describe('Dropdown', () => {
  it('opens the closed list with Enter and selects an option from the keyboard', async () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'a' } })
    const trigger = (): ReturnType<typeof wrapper.find> => wrapper.find('.select-base__value')

    const openEvent = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })
    trigger().element.dispatchEvent(openEvent)
    await nextTick()

    expect(wrapper.find('.select-base-options').exists()).toBe(true)
    expect(openEvent.defaultPrevented).toBe(true)

    await trigger().trigger('keydown', { key: 'ArrowDown' })
    await trigger().trigger('keydown', { key: 'Enter' })

    expect(wrapper.emitted('update:modelValue')).toEqual([['b']])
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })

  it('marks the selected option and starts keyboard navigation from it', async () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'b' } })
    const trigger = (): ReturnType<typeof wrapper.find> => wrapper.find('.select-base__value')

    await trigger().trigger('keydown', { key: 'Enter' })
    await nextTick()

    const items = wrapper.findAll('.select-base-options__item')
    expect(items[0]?.attributes('aria-selected')).toBe('false')
    expect(items[1]?.attributes('aria-selected')).toBe('true')
    expect(trigger().attributes('aria-activedescendant')).toBe(items[1]?.attributes('id'))

    await trigger().trigger('keydown', { key: 'Enter' })

    expect(wrapper.emitted('update:modelValue')).toEqual([['b']])
  })
})

describe('Dropdown contract (TC-15)', () => {
  it('shows the selected option title and falls back to the raw value', () => {
    const matched = mount(Dropdown, { props: { options, modelValue: 'b' } })
    expect(matched.find('.select-base__title').text()).toBe('Beta')

    const unmatched = mount(Dropdown, { props: { options, modelValue: 'zzz' } })
    expect(unmatched.find('.select-base__title').text()).toBe('zzz')
  })

  it('renders the trailing slot inside the trigger', () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a' },
      slots: { trailing: '<span class="trailing-content">tail</span>' },
    })

    expect(wrapper.find('.select-base__value .trailing-content').exists()).toBe(true)
  })

  it('emits update:modelValue and closes the list after a click', async () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'a' } })

    await wrapper.find('.select-base__value').trigger('click')
    await wrapper.findAll('.select-base-options__item')[1]?.trigger('click')

    expect(wrapper.emitted('update:modelValue')).toEqual([['b']])
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })

  it('forwards width and a custom maxVisible to the list', () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a', width: '240px', maxVisible: 2 },
    })
    const base = wrapper.findComponent(SelectBase)

    expect(base.props('width')).toBe('240px')
    expect(base.props('maxVisible')).toBe(2)
  })

  it('passes disabled and ariaLabelledby to the trigger', async () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a', disabled: true, ariaLabelledby: 'field-label' },
    })
    const trigger = wrapper.find('.select-base__value')

    expect(trigger.attributes('aria-disabled')).toBe('true')
    expect(trigger.attributes('aria-labelledby')).toBe('field-label')

    await trigger.trigger('click')
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })

  it('does not expose close, SelectBase is the only control that does', () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'a' } })

    expect((wrapper.vm as unknown as { close?: unknown }).close).toBeUndefined()
  })
})

describe('Dropdown list (TC-16)', () => {
  it('passes the default maxVisible of three to the list', () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'a' } })

    expect(wrapper.findComponent(SelectBase).props('maxVisible')).toBe(3)
  })

  it('opens downward by default and upward with openUp', async () => {
    const down = mount(Dropdown, { props: { options, modelValue: 'a' } })
    await down.find('.select-base__value').trigger('click')
    expect(down.find('.select-base').classes()).not.toContain('select-base--up')

    const up = mount(Dropdown, { props: { options, modelValue: 'a', openUp: true } })
    await up.find('.select-base__value').trigger('click')
    expect(up.find('.select-base').classes()).toContain('select-base--up')
  })

  it('closes the open list on Escape', async () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'a' } })
    const trigger = wrapper.find('.select-base__value')

    await trigger.trigger('click')
    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    await trigger.trigger('keydown', { key: 'Escape' })
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
  })
})

describe('Dropdown field (label, hint, invalid)', () => {
  it('renders the label element and names the trigger through aria-labelledby', () => {
    const wrapper = mount(Dropdown, { props: { options, modelValue: 'a', label: 'Версия' } })
    const label = wrapper.get('label.dropdown__label')
    const trigger = wrapper.get('.select-base__value')

    expect(label.text()).toBe('Версия')
    expect(label.attributes('id')).toBeTruthy()
    expect(trigger.attributes('aria-labelledby')).toBe(label.attributes('id'))
    expect(wrapper.find('.dropdown__hint').exists()).toBe(false)
  })

  it('keeps the existing ariaLabelledby prop when there is no label', () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a', ariaLabelledby: 'field-label' },
    })

    expect(wrapper.get('.select-base__value').attributes('aria-labelledby')).toBe('field-label')
    expect(wrapper.find('.dropdown__label').exists()).toBe(false)
  })

  it('renders the hint and describes the trigger by it', () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a', hint: 'Не более 20 символов' },
    })
    const hint = wrapper.get('p.dropdown__hint')
    const trigger = wrapper.get('.select-base__value')

    expect(hint.text()).toBe('Не более 20 символов')
    expect(hint.attributes('id')).toBeTruthy()
    expect(trigger.attributes('aria-describedby')).toBe(hint.attributes('id'))
    expect(hint.classes()).not.toContain('dropdown__hint--error')
    expect(trigger.attributes('aria-invalid')).toBeUndefined()
  })

  it('marks the control invalid and colors the hint with the error tone', () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a', invalid: true, hint: 'Обязательное поле' },
    })
    const trigger = wrapper.get('.select-base__value')
    const hint = wrapper.get('p.dropdown__hint')

    expect(wrapper.get('.dropdown').classes()).toContain('dropdown--invalid')
    expect(wrapper.get('.select-base').classes()).toContain('select-base--invalid')
    expect(trigger.attributes('aria-invalid')).toBe('true')
    expect(hint.classes()).toContain('dropdown__hint--error')
  })

  it('keeps consumer classes on the SelectBase element', () => {
    const wrapper = mount(Dropdown, {
      props: { options, modelValue: 'a', label: 'Версия' },
      attrs: { class: 'form__select' },
    })

    expect(wrapper.get('.select-base').classes()).toContain('form__select')
    expect(wrapper.get('.dropdown').classes()).not.toContain('form__select')
  })

  it('matches the Input label and hint conventions in the style block', () => {
    const source = readFileSync(join(process.cwd(), 'src/06-shared/components/Dropdown.vue'), 'utf-8')

    expect(source).not.toContain('scoped')
    expect(source).toContain('gap: var(--space-8)')
    expect(source).toContain('font-size: var(--text-button)')
    expect(source).toContain('font-weight: var(--weight-medium)')
    expect(source).toContain('var(--login-text-secondary)')
    expect(source).toContain('font-size: var(--text-caption)')
    expect(source).toContain('var(--login-text-muted)')
    expect(source).toContain('color: var(--error)')
  })
})


const dropdownSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Dropdown.vue'), 'utf-8')
const dropdownStyle = dropdownSource.slice(dropdownSource.indexOf('<style'), dropdownSource.indexOf('</style>'))

describe('Dropdown field layout', () => {
  it('keeps inline-size containment off the root so a flex row does not collapse it to zero width', () => {
    expect(dropdownStyle).not.toContain('container-type')
  })

  it('dissolves the bare wrapper so consumer classes size the select directly', () => {
    const bare = mount(Dropdown, { props: { options, modelValue: 'a' } })

    expect(bare.get('.dropdown').classes()).toContain('dropdown--bare')
    expect(dropdownStyle).toMatch(/&--bare\s*\{[^}]*display:\s*contents/)
    expect(dropdownStyle).toMatch(/&--bare\s*>\s*&__field\s*\{[^}]*display:\s*contents/)

    bare.unmount()
  })

  it('keeps a labeled field wrapped and wraps the control under the label when narrow', () => {
    const labeled = mount(Dropdown, { props: { options, modelValue: 'a', label: 'Версия' } })

    expect(labeled.get('.dropdown').classes()).not.toContain('dropdown--bare')
    expect(labeled.get('.dropdown').classes()).toContain('dropdown--labeled')
    expect(dropdownStyle).toMatch(/&--labeled\s*>\s*&__field\s*\{[^}]*flex-flow:\s*row wrap/)

    labeled.unmount()
  })
})
