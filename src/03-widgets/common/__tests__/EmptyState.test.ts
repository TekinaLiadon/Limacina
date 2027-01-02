import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import EmptyState from '../EmptyState.vue'

const source = readFileSync(join(process.cwd(), 'src/03-widgets/common/EmptyState.vue'), 'utf-8')

describe('EmptyState', () => {
  it('renders the title and the text', () => {
    const wrapper = mount(EmptyState, {
      props: { title: 'Ничего не найдено', text: 'Измените запрос' },
    })

    expect(wrapper.get('.empty-state__title').text()).toBe('Ничего не найдено')
    expect(wrapper.get('.empty-state__text').text()).toBe('Измените запрос')
  })

  it('omits the text paragraph without text', () => {
    const wrapper = mount(EmptyState, { props: { title: 'Пусто' } })

    expect(wrapper.find('.empty-state__text').exists()).toBe(false)
  })

  it('renders the icon slot hidden from the screen reader', () => {
    const wrapper = mount(EmptyState, {
      props: { title: 'Пусто' },
      slots: { icon: '<svg class="probe-icon" />' },
    })
    const icon = wrapper.get('.empty-state__icon')

    expect(icon.attributes('aria-hidden')).toBe('true')
    expect(icon.find('.probe-icon').exists()).toBe(true)
  })

  it('omits the icon wrapper without the icon slot', () => {
    const wrapper = mount(EmptyState, { props: { title: 'Пусто' } })

    expect(wrapper.find('.empty-state__icon').exists()).toBe(false)
  })

  it('renders the action in the default slot inside its wrapper', () => {
    const wrapper = mount(EmptyState, {
      props: { title: 'Пусто', text: 'Добавьте первый' },
      slots: { default: '<button type="button" class="probe-action">Добавить</button>' },
    })

    expect(wrapper.get('.empty-state__action .probe-action').text()).toBe('Добавить')
  })

  it('omits the action wrapper without the default slot', () => {
    const wrapper = mount(EmptyState, { props: { title: 'Пусто' } })

    expect(wrapper.find('.empty-state__action').exists()).toBe(false)
  })
})

describe('EmptyState style contract', () => {
  it('builds on the shared empty-state mixins without scoped styles', () => {
    expect(source).not.toContain('scoped')
    expect(source).toContain('@use \'@/01-app/assets/mixins\'')
    expect(source).toContain('@include mixins.empty-state;')
    expect(source).toContain('@include mixins.empty-state-icon;')
    expect(source).toContain('@include mixins.empty-state-text;')
    expect(source).toContain('@include mixins.title-typography;')
  })

  it('keeps the title and text classes the widgets look for', () => {
    expect(source).toContain('class="empty-state"')
    expect(source).toContain('class="empty-state__icon"')
    expect(source).toContain('class="empty-state__title"')
    expect(source).toContain('class="empty-state__text"')
    expect(source).toContain('class="empty-state__action"')
  })
})
