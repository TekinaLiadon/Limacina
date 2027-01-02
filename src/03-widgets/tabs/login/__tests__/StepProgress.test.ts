import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import type { StepProgressItem } from '@/06-shared'
import StepProgress from '../StepProgress.vue'

const buildStep = (overrides: Partial<StepProgressItem> = {}): StepProgressItem => ({
  key: 'step',
  label: 'Шаг',
  status: 'active',
  skipped: false,
  untracked: false,
  current: 0,
  total: 0,
  detail: '',
  error: '',
  shownAt: 0,
  ...overrides,
})

const mountStepProgress = (steps: StepProgressItem[]) =>
  mount(StepProgress, { props: { steps } })

describe('StepProgress', () => {
  it('renders every step with its status modifier, indicator and label', () => {
    const wrapper = mountStepProgress([
      buildStep({ key: 'a', label: 'Проверка Java', status: 'done' }),
      buildStep({ key: 'b', label: 'Проверка файлов', status: 'active' }),
      buildStep({ key: 'c', label: 'Проверка модов', status: 'pending' }),
      buildStep({ key: 'd', label: 'Ошибка', status: 'error' }),
    ])

    const items = wrapper.findAll('.step-progress__item')
    expect(items).toHaveLength(4)
    expect(items[0]?.classes()).toContain('step-progress__item--done')
    expect(items[1]?.classes()).toContain('step-progress__item--active')
    expect(items[2]?.classes()).toContain('step-progress__item--pending')
    expect(items[3]?.classes()).toContain('step-progress__item--error')
    expect(items[0]?.get('.step-progress__indicator').text()).toBe('✓')
    expect(items[1]?.get('.step-progress__indicator').text()).toBe('●')
    expect(items[2]?.get('.step-progress__indicator').text()).toBe('○')
    expect(items[3]?.get('.step-progress__indicator').text()).toBe('✕')
    expect(items[0]?.get('.step-progress__label').text()).toContain('Проверка Java')
    expect(items[3]?.get('.step-progress__label').text()).toContain('Ошибка')

    wrapper.unmount()
  })

  it('shows the counter only for the active step with a positive total', () => {
    const wrapper = mountStepProgress([
      buildStep({ key: 'a', status: 'done', current: 4, total: 4 }),
      buildStep({ key: 'b', status: 'active', current: 3, total: 10 }),
      buildStep({ key: 'c', status: 'pending', current: 0, total: 5 }),
    ])

    const counters = wrapper.findAll('.step-progress__counter')
    expect(counters).toHaveLength(1)
    expect(counters[0]?.text()).toBe('3/10')
    expect(wrapper.findAll('.step-progress__item')[1]?.find('.step-progress__counter').exists()).toBe(true)

    wrapper.unmount()
  })

  it('hides the counter when the active step has no total', () => {
    const wrapper = mountStepProgress([buildStep({ status: 'active', current: 0, total: 0 })])

    expect(wrapper.find('.step-progress__counter').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the active detail, the skipped note and the error text as sublabels', () => {
    const wrapper = mountStepProgress([
      buildStep({ key: 'a', status: 'done', skipped: true }),
      buildStep({ key: 'b', status: 'active', detail: 'Скачивание библиотек' }),
      buildStep({ key: 'c', status: 'error', error: 'Не удалось проверить' }),
    ])

    const sublabels = wrapper.findAll('.step-progress__sublabel')
    expect(sublabels.map((item) => item.text())).toEqual([
      'Уже установлено',
      'Скачивание библиотек',
      'Не удалось проверить',
    ])

    wrapper.unmount()
  })

  it('keeps completed and pending steps visible while another step is active', () => {
    const wrapper = mountStepProgress([
      buildStep({ key: 'a', status: 'done' }),
      buildStep({ key: 'b', status: 'active' }),
      buildStep({ key: 'c', status: 'pending' }),
    ])

    expect(wrapper.findAll('.step-progress__item')).toHaveLength(3)

    wrapper.unmount()
  })
})
