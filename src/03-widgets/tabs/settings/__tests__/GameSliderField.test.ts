import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import GameSliderField from '../game/GameSliderField.vue'

const mountField = (modelValue: number, min = 0, max = 1) =>
  mount(GameSliderField, { props: { label: 'Общая громкость', modelValue, min, max, step: 0.05 } })

describe('GameSliderField', () => {
  it('names the range input by its visible label', () => {
    const wrapper = mountField(0.5)

    const input = wrapper.get('input[type="range"]')
    const id = input.attributes('id')
    expect(id).toBeTruthy()
    expect(wrapper.get(`label[for="${id}"]`).text()).toBe('Общая громкость')

    wrapper.unmount()
  })

  it('is reachable from the keyboard', () => {
    const wrapper = mountField(0.5)
    const input = wrapper.get('input[type="range"]')

    expect(input.attributes('disabled')).toBeUndefined()
    expect(input.attributes('tabindex')).toBeUndefined()
    expect(input.attributes('aria-hidden')).toBeUndefined()

    wrapper.unmount()
  })

  it('shows the fraction of the range as a percent for the 0..1 sliders', () => {
    const wrapper = mountField(0.5)

    expect(wrapper.get('.game-slider-field__value').text()).toBe('50%')

    wrapper.unmount()
  })

  it('shows the raw value for the sliders with another range', () => {
    const wrapper = mountField(12, 2, 32)

    expect(wrapper.get('.game-slider-field__value').text()).toBe('12')

    wrapper.unmount()
  })

  it('emits the typed number when the range moves', async () => {
    const wrapper = mountField(0.5)

    await wrapper.get('input[type="range"]').setValue('0.75')

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([0.75])

    wrapper.unmount()
  })
})
