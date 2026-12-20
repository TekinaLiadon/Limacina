import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import PathPicker from '../PathPicker.vue'

const mountPicker = (props: Record<string, unknown> = {}) =>
  mount(PathPicker, {
    props: { label: 'Путь к лаунчеру', modelValue: '/home/limacina', ...props },
  })

describe('PathPicker', () => {
  it('shows the path in a disabled field named by the row label', () => {
    const wrapper = mountPicker({ placeholder: 'Путь не установлен', hint: 'Здесь хранятся профили' })
    const input = wrapper.get('input')
    const label = wrapper.get('.settings-row__label')

    expect((input.element as HTMLInputElement).value).toBe('/home/limacina')
    expect(input.attributes('disabled')).toBeDefined()
    expect(input.attributes('placeholder')).toBe('Путь не установлен')
    expect(input.attributes('aria-labelledby')).toBe(label.attributes('id'))
    expect(label.text()).toBe('Путь к лаунчеру')
    expect(wrapper.get('.settings-row__hint').text()).toBe('Здесь хранятся профили')
  })

  it('labels the browse button Обзор by default and emits browse', async () => {
    const wrapper = mountPicker()
    const browse = wrapper.get('.path-picker__browse-btn')

    expect(browse.text()).toBe('Обзор')

    await browse.trigger('click')
    expect(wrapper.emitted('browse')).toHaveLength(1)
  })

  it('takes a custom button label', () => {
    const wrapper = mountPicker({ buttonLabel: 'Выбрать' })

    expect(wrapper.get('.path-picker__browse-btn').text()).toBe('Выбрать')
  })

  it('renders no hint when none is given', () => {
    expect(mountPicker().find('.settings-row__hint').exists()).toBe(false)
  })
})
