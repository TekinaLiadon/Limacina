import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ModrinthViews from '../ModrinthViews.vue'
import { SegmentedControl } from '@/06-shared'

type ViewsProps = {
  activeView: 'catalog' | 'installed'
  installedCount: number
  updatesCount: number
}

const mountViews = (overrides: Partial<ViewsProps> = {}) =>
  mount(ModrinthViews, {
    attachTo: document.body,
    props: {
      activeView: 'catalog',
      installedCount: 0,
      updatesCount: 0,
      ...overrides,
    } satisfies ViewsProps,
  })

describe('ModrinthViews', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('renders the views through the shared segmented control', () => {
    const wrapper = mountViews()

    const control = wrapper.findComponent(SegmentedControl)
    expect(control.exists()).toBe(true)
    const controlProps = control.vm.$props as unknown as Record<string, unknown>
    expect(controlProps.semantics).toBe('tabs')
    expect(controlProps.ariaLabel).toBe('Режим модов')
    expect(controlProps.panelId).toBe('modrinth-view-panel')
    expect(controlProps.idPrefix).toBe('modrinth-view')

    wrapper.unmount()
  })

  it('keeps the tab ids the view panel names itself by', () => {
    const wrapper = mountViews()

    expect(wrapper.findAll('[role="tab"]').map((node) => node.attributes('id'))).toEqual([
      'modrinth-view-catalog',
      'modrinth-view-installed',
    ])

    wrapper.unmount()
  })

  it('marks the active view and shows the installed counters', () => {
    const wrapper = mountViews({ activeView: 'installed', installedCount: 4, updatesCount: 2 })

    const tablist = wrapper.get('[role="tablist"]')
    expect(tablist.attributes('aria-label')).toBe('Режим модов')

    const tabs = wrapper.findAll('[role="tab"]')
    expect(tabs).toHaveLength(2)
    expect(tabs[0]?.attributes('aria-selected')).toBe('false')
    expect(tabs[0]?.attributes('tabindex')).toBe('-1')
    expect(tabs[1]?.attributes('aria-selected')).toBe('true')
    expect(tabs[1]?.attributes('tabindex')).toBe('0')
    expect(tabs[1]?.attributes('aria-controls')).toBe('modrinth-view-panel')

    const counts = wrapper.findAll('.segmented__count')
    expect(counts.map((node) => node.text())).toEqual(['4', '2'])
    expect(counts[1]?.classes()).toContain('segmented__count--accent')

    wrapper.unmount()
  })

  it('hides the update counter when there is nothing to update', () => {
    const wrapper = mountViews()

    const counts = wrapper.findAll('.segmented__count')
    expect(counts).toHaveLength(1)
    expect(counts[0]?.text()).toBe('0')

    wrapper.unmount()
  })

  it('switches the view on click', async () => {
    const wrapper = mountViews()

    await wrapper.findAll('[role="tab"]')[1]?.trigger('click')

    expect(wrapper.emitted('update:activeView')?.[0]).toEqual(['installed'])

    wrapper.unmount()
  })

  it('moves the roving focus with arrow keys and switches the view along with it', async () => {
    const wrapper = mountViews()

    const tabs = wrapper.findAll('[role="tab"]')
    const [firstTab] = tabs
    if (!firstTab) throw new Error('Нет первой вкладки')
    ;(firstTab.element as HTMLElement).focus()
    await firstTab.trigger('keydown', { key: 'ArrowRight' })

    expect(document.activeElement).toBe(tabs[1]?.element)
    expect(wrapper.emitted('update:activeView')?.[0]).toEqual(['installed'])

    wrapper.unmount()
  })

  it('keeps the view when the active tab is clicked again', async () => {
    const wrapper = mountViews()

    await wrapper.findAll('[role="tab"]')[0]?.trigger('click')

    expect(wrapper.emitted('update:activeView')).toBeUndefined()

    wrapper.unmount()
  })
})
