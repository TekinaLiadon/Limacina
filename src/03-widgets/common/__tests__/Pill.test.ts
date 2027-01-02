import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Pill from '../Pill.vue'

const source = readFileSync(join(process.cwd(), 'src/03-widgets/common/Pill.vue'), 'utf-8')

const mountPill = (props: Record<string, unknown> = {}, slots: Record<string, string> = {}) =>
  mount(Pill, {
    props: { label: 'Проект', ...props } as never,
    slots,
  })

describe('Pill', () => {
  it('renders the label inside the main button and emits select with the click event', async () => {
    const wrapper = mountPill()
    const button = wrapper.get('.pill__button')

    expect(button.attributes('type')).toBe('button')
    expect(button.get('.pill__label').text()).toBe('Проект')

    await button.trigger('click')

    const events = wrapper.emitted('select')
    expect(events).toHaveLength(1)
    expect(events?.[0]?.[0]).toBeInstanceOf(MouseEvent)
  })

  it('emits select when the pill itself is clicked', async () => {
    const wrapper = mountPill()

    await wrapper.get('.pill').trigger('click')

    expect(wrapper.emitted('select')).toHaveLength(1)
  })

  it('renders the leading, count and trailing slots around the label', () => {
    const wrapper = mountPill({}, {
      leading: '<img class="pill-cover" src="cover.png" alt="">',
      count: '3',
      trailing: '<span class="pill-chevron">v</span>',
    })
    const button = wrapper.get('.pill__button')
    const children = Array.from(button.element.children)

    expect(wrapper.find('.pill__leading .pill-cover').exists()).toBe(true)
    expect(wrapper.get('.pill__count').text()).toBe('3')
    expect(wrapper.find('.pill__trailing .pill-chevron').exists()).toBe(true)
    expect(children.indexOf(wrapper.get('.pill__leading').element))
      .toBeLessThan(children.indexOf(wrapper.get('.pill__label').element))
    expect(children.indexOf(wrapper.get('.pill__label').element))
      .toBeLessThan(children.indexOf(wrapper.get('.pill__count').element))
    expect(children.indexOf(wrapper.get('.pill__count').element))
      .toBeLessThan(children.indexOf(wrapper.get('.pill__trailing').element))
  })

  it('marks the active state and aria-pressed unless the button carries a tab role', async () => {
    const active = mountPill({ active: true })
    expect(active.get('.pill').classes()).toContain('pill--active')
    expect(active.get('.pill__button').attributes('aria-pressed')).toBe('true')

    const idle = mountPill({ active: false })
    expect(idle.get('.pill').classes()).not.toContain('pill--active')
    expect(idle.get('.pill__button').attributes('aria-pressed')).toBe('false')

    const action = mountPill({}, {})
    expect(action.get('.pill__button').attributes('aria-pressed')).toBe('false')

    const tab = mount(Pill, {
      props: { label: 'Вкладка', active: true },
      attrs: { role: 'tab', 'aria-selected': 'true' },
    })
    expect(tab.get('.pill__button').attributes('aria-pressed')).toBeUndefined()
  })

  it('shows the close button only when closable and emits close without select', async () => {
    const plain = mountPill()
    expect(plain.find('.pill__close').exists()).toBe(false)

    const closable = mountPill({ closable: true, label: 'Поток' })
    const close = closable.get('.pill__close')

    expect(close.attributes('aria-label')).toBe('Закрыть Поток')
    expect(close.get('.pill__close-mark').text()).toBe('×')

    await close.trigger('click')

    expect(closable.emitted('close')).toHaveLength(1)
    expect(closable.emitted('select')).toBeUndefined()
  })

  it('disables both buttons and blocks select and close', async () => {
    const wrapper = mountPill({ disabled: true, closable: true })
    const button = wrapper.get('.pill__button')
    const close = wrapper.get('.pill__close')

    expect(wrapper.get('.pill').classes()).toContain('pill--disabled')
    expect(button.attributes('disabled')).toBeDefined()
    expect(close.attributes('disabled')).toBeDefined()

    await wrapper.get('.pill').trigger('click')
    await close.trigger('click')

    expect(wrapper.emitted('select')).toBeUndefined()
    expect(wrapper.emitted('close')).toBeUndefined()
  })

  it('lands consumer classes on the pill root and forwards button attributes to the main button', () => {
    const wrapper = mount(Pill, {
      props: { label: 'Вкладка', active: true },
      attrs: { class: 'home-toolbar__pill', role: 'tab', 'aria-selected': 'true', tabindex: '0' },
    })
    const button = wrapper.get('.pill__button')

    expect(wrapper.get('.pill').classes()).toContain('home-toolbar__pill')
    expect(wrapper.get('.pill').attributes('role')).toBeUndefined()
    expect(button.attributes('role')).toBe('tab')
    expect(button.attributes('aria-selected')).toBe('true')
    expect(button.attributes('tabindex')).toBe('0')
  })
})

describe('Pill style contract', () => {
  it('builds the pill from tokens without scoped styles', () => {
    expect(source).not.toContain('scoped')
    expect(source).toContain('@use \'@/01-app/assets/mixins\'')
    expect(source).toContain('border-radius: var(--radius-pill)')
    expect(source).toContain('background: var(--surface-light)')
    expect(source).toContain('var(--surface-active)')
    expect(source).toContain('var(--surface-hover)')
    expect(source).toContain('var(--login-text-primary)')
    expect(source).toContain('@include mixins.text(caption, secondary)')
    expect(source).toContain('@include mixins.truncate')
  })

  it('uses the shared count badge mixin for the count slot', () => {
    expect(source).toContain('@include mixins.badge-count')
    expect(source).toContain('&__count')
  })

  it('sizes the pill from the tiny control height token', () => {
    expect(source).toContain('height: var(--control-height-xs)')
  })
})
