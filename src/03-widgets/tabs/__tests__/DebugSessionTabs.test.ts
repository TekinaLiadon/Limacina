import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import DebugSessionTabs from '../DebugSessionTabs.vue'

const defaultTabs = [
  { name: 'Cordelia', isLive: false },
  { name: 'Steve', isLive: true },
]

const mountTabs = (
  tabs: { name: string; isLive: boolean }[] = defaultTabs,
  activeSession: string | null = null,
) => mount(DebugSessionTabs, {
  props: { tabs, activeSession },
  attachTo: document.body,
})

const lastSelect = (wrapper: ReturnType<typeof mountTabs>): unknown[] | undefined => {
  const events = wrapper.emitted('select')
  return events?.[events.length - 1]
}

describe('DebugSessionTabs', () => {
  it('renders pills with roving tabs and a close cross only on closed sessions', () => {
    const wrapper = mountTabs()
    const tablist = wrapper.get('[role="tablist"]')
    const tabs = tablist.findAll('[role="tab"]')
    const ids = tabs.map((tab) => tab.attributes('id'))

    expect(tablist.attributes('aria-label')).toBe('Потоки консоли')
    expect(tabs.map((tab) => tab.text())).toEqual(['Все', 'Cordelia', 'Steve'])
    expect(wrapper.findAll('.pill')).toHaveLength(3)
    expect(tabs[0]?.attributes('aria-selected')).toBe('true')
    expect(tabs[0]?.attributes('tabindex')).toBe('0')
    expect(tabs.slice(1).every((tab) => tab.attributes('tabindex') === '-1')).toBe(true)
    expect(ids.every((id) => typeof id === 'string' && id !== '')).toBe(true)
    expect(new Set(ids).size).toBe(3)
    expect(tablist.get('.pill--active').text()).toBe('Все')

    const close = tablist.get('[aria-label="Закрыть лог сессии Cordelia"]')
    expect(close.classes()).toContain('debug-session-tabs__chip-close')
    expect(close.classes()).toContain('icon-button')
    expect(tablist.find('[aria-label="Закрыть лог сессии Steve"]').exists()).toBe(false)

    wrapper.unmount()
  })

  it('selects a session on click and closes without selecting', async () => {
    const wrapper = mountTabs(defaultTabs, 'Steve')
    const tabs = wrapper.findAll('[role="tab"]')

    await tabs[1]?.trigger('click')
    expect(wrapper.emitted('select')).toEqual([['Cordelia']])

    await wrapper.get('[aria-label="Закрыть лог сессии Cordelia"]').trigger('click')
    expect(wrapper.emitted('close')).toEqual([['Cordelia']])
    expect(wrapper.emitted('select')).toEqual([['Cordelia']])

    wrapper.unmount()
  })

  it('moves focus and selection across tabs with arrow keys, Home and End', async () => {
    const wrapper = mountTabs()
    const tabs = wrapper.findAll('[role="tab"]')
    const ids = tabs.map((tab) => tab.attributes('id'))

    ;(tabs[0]!.element as HTMLElement).focus()
    await tabs[0]!.trigger('keydown', { key: 'ArrowRight' })

    expect(lastSelect(wrapper)).toEqual(['Cordelia'])
    expect(document.activeElement?.id).toBe(ids[1])

    await tabs[1]!.trigger('keydown', { key: 'End' })

    expect(lastSelect(wrapper)).toEqual(['Steve'])
    expect(document.activeElement?.id).toBe(ids[2])

    await tabs[2]!.trigger('keydown', { key: 'Home' })

    expect(lastSelect(wrapper)).toEqual([null])
    expect(document.activeElement?.id).toBe(ids[0])

    wrapper.unmount()
  })
})
