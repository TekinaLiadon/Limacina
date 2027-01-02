import { beforeEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { SegmentedControl } from '@/06-shared'
import { useSettingsStore } from '@/05-entities'
import { useThemeSwitchState } from '@/04-features/theme/useTheme'
import ThemeModeToggle from '../ThemeModeToggle.vue'

const mountToggle = (variant: 'icons' | 'labels' = 'labels', attrs: Record<string, string> = {}) =>
  mount(ThemeModeToggle, {
    props: { variant },
    attrs,
    global: { plugins: [createPinia()] },
  })

const segments = (wrapper: ReturnType<typeof mountToggle>) =>
  wrapper.findAll('.segmented__item')

describe('ThemeModeToggle', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('renders the modes through the shared segmented control', () => {
    const wrapper = mountToggle()

    const control = wrapper.findComponent(SegmentedControl)
    expect(control.exists()).toBe(true)
    const controlProps = control.vm.$props as unknown as Record<string, unknown>
    expect(controlProps.variant).toBe('compact')
    expect(controlProps.ariaLabel).toBe('Режим темы')
    expect(control.classes().sort()).toEqual(['segmented', 'segmented--compact', 'theme-mode-toggle'])
    expect(control.classes()).not.toContain('theme-mode-toggle--labels')

    wrapper.unmount()
  })

  it('marks the active mode from the settings store', () => {
    useSettingsStore().setTheme('default', 'dark')
    const wrapper = mountToggle()

    const [dark, light] = segments(wrapper)
    expect(dark?.classes()).toContain('segmented__item--active')
    expect(dark?.attributes('aria-pressed')).toBe('true')
    expect(light?.classes()).not.toContain('segmented__item--active')
    expect(light?.attributes('aria-pressed')).toBe('false')

    wrapper.unmount()
  })

  it('names the group by the labelledby attribute passed through', () => {
    const wrapper = mountToggle('labels', { 'aria-labelledby': 'row-label' })

    expect(wrapper.find('.segmented').attributes('aria-labelledby')).toBe('row-label')

    wrapper.unmount()
  })

  it('shows the mode labels without icons, tooltips or extra names for the labels variant', () => {
    const wrapper = mountToggle()

    expect(segments(wrapper).map((segment) => segment.text())).toEqual(['Тёмная', 'Светлая'])
    expect(wrapper.findAll('svg').length).toBe(0)
    expect(segments(wrapper).every((segment) => segment.attributes('aria-label') === undefined)).toBe(true)
    expect(wrapper.findAll('[role="tooltip"]').map((bubble) => bubble.text())).toEqual(['', ''])

    wrapper.unmount()
  })

  it('switches the theme mode on click', async () => {
    useSettingsStore().setTheme('default', 'dark')
    const wrapper = mountToggle()

    const [, light] = segments(wrapper)
    await light?.trigger('click')

    expect(useSettingsStore().themeMode).toBe('light')

    wrapper.unmount()
  })

  it('disables the segments while the theme switch animation runs', async () => {
    const wrapper = mountToggle()
    const { isSwitching } = useThemeSwitchState()

    expect(segments(wrapper).every((segment) => segment.attributes('disabled') === undefined)).toBe(true)

    isSwitching.value = true
    await nextTick()

    expect(segments(wrapper).every((segment) => segment.attributes('disabled') !== undefined)).toBe(true)

    isSwitching.value = false
    await nextTick()
    expect(segments(wrapper).every((segment) => segment.attributes('disabled') === undefined)).toBe(true)

    wrapper.unmount()
  })

  it('renders icon segments on the plain variant for the icons variant', () => {
    const wrapper = mountToggle('icons')

    const control = wrapper.findComponent(SegmentedControl)
    const controlProps = control.vm.$props as unknown as Record<string, unknown>
    expect(controlProps.variant).toBe('plain')
    expect(wrapper.find('.segmented').classes()).toContain('segmented--plain')
    expect(wrapper.findAll('svg.icon')).toHaveLength(2)
    expect(wrapper.findAll('svg.theme-mode-toggle__icon')).toHaveLength(2)
    expect(wrapper.find('button[aria-label="Тёмная тема"]').exists()).toBe(true)
    expect(wrapper.find('button[aria-label="Светлая тема"]').exists()).toBe(true)
    expect(wrapper.findAll('[role="tooltip"]').map((bubble) => bubble.text())).toEqual(['Тёмная тема', 'Светлая тема'])

    wrapper.unmount()
  })
})
