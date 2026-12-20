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
