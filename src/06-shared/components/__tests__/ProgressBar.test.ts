import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ProgressBar from '../ProgressBar.vue'

const componentSource = readFileSync(join(process.cwd(), 'src/06-shared/components/ProgressBar.vue'), 'utf-8')

const styleBlock = (): string => componentSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const mountProgressBar = (props: Record<string, unknown> = {}) =>
  mount(ProgressBar, { props: { progress: 0, ...props } })

type ProgressBarWrapper = ReturnType<typeof mountProgressBar>

const fillTransform = (wrapper: ProgressBarWrapper): string =>
  (wrapper.find('.progress-bar__fill').element as HTMLElement).style.transform

describe('ProgressBar', () => {
  it.each([
    [30, 'scaleX(0.3)'],
    [100, 'scaleX(1)'],
    [250, 'scaleX(1)'],
    [-5, 'scaleX(0)'],
  ])('scales the fill of progress %i to the clamped value', (progress, transform) => {
    const wrapper = mountProgressBar({ progress })

    expect(fillTransform(wrapper)).toBe(transform)

    wrapper.unmount()
  })

  it('follows progress changes with the clamped scale', async () => {
    const wrapper = mountProgressBar({ progress: 30 })

    await wrapper.setProps({ progress: 60 })
    expect(fillTransform(wrapper)).toBe('scaleX(0.6)')

    wrapper.unmount()
  })

  it('moves the fill with a CSS transition instead of a script animation', () => {
    const fill = styleBlock().match(/&__fill\s*\{([^}]*)\}/)?.[1] ?? ''

    expect(fill).toMatch(/transition:\s*transform var\(--duration-base\) var\(--ease-out\)/)
    expect(componentSource).not.toContain('animejs')
  })

  it('drops the transition when the bar is not animated', async () => {
    const wrapper = mountProgressBar({ progress: 30 })

    expect(wrapper.find('.progress-bar__fill').classes()).not.toContain('progress-bar__fill--static')

    await wrapper.setProps({ animated: false })
    expect(wrapper.find('.progress-bar__fill').classes()).toContain('progress-bar__fill--static')
    expect(fillTransform(wrapper)).toBe('scaleX(0.3)')

    wrapper.unmount()
  })

  it('exposes an accessible name and value text', () => {
    const wrapper = mountProgressBar({ progress: 42 })

    const bar = wrapper.find('[role="progressbar"]')
    expect(bar.attributes('aria-label')).toBe('Прогресс')
    expect(bar.attributes('aria-valuenow')).toBe('42')
    expect(bar.attributes('aria-valuetext')).toBe('42%')
  })

  it('accepts a custom accessible name', () => {
    const wrapper = mountProgressBar({ progress: 10, ariaLabel: 'Проверка файлов' })

    expect(wrapper.find('[role="progressbar"]').attributes('aria-label')).toBe('Проверка файлов')
  })

  it.each([0, 46, 100])('keeps progress %i in the value attributes and the label', (progress) => {
    const wrapper = mountProgressBar({ progress })
    const bar = wrapper.find('[role="progressbar"]')

    expect(bar.attributes('aria-valuenow')).toBe(String(progress))
    expect(bar.attributes('aria-valuetext')).toBe(`${progress}%`)
    expect(wrapper.find('.progress-bar__label').text()).toBe(`${progress}%`)
  })

  it('keeps the value range attributes', () => {
    const wrapper = mountProgressBar({ progress: 46 })
    const bar = wrapper.find('[role="progressbar"]')

    expect(bar.attributes('aria-valuemin')).toBe('0')
    expect(bar.attributes('aria-valuemax')).toBe('100')
  })

  it('shows the value in the monospace caption with a 12 gap', () => {
    const style = styleBlock()

    expect(style).toMatch(/font-family:\s*var\(--font-mono\)/)
    expect(style).toMatch(/font-size:\s*var\(--text-(mono|caption)\)/)
    expect(style).toMatch(/gap:\s*var\(--space-12\)/)
  })

  it('paints the value with the secondary text token', () => {
    expect(styleBlock()).toMatch(/color:\s*var\(--login-text-secondary\)/)
  })

  it('keeps the value attributes when the visible label is hidden', () => {
    const wrapper = mountProgressBar({ showLabel: false })
    const bar = wrapper.find('[role="progressbar"]')

    expect(wrapper.find('.progress-bar__label').exists()).toBe(false)
    expect(bar.attributes('aria-valuenow')).toBe('0')
    expect(bar.attributes('aria-valuetext')).toBe('0%')
  })

  it('draws the track with the subtle ring', () => {
    expect(styleBlock()).toMatch(/var\(--border-subtle\)|mixins\.slider-track/)
  })

  it('draws the 6 high track', () => {
    expect(styleBlock()).toMatch(/height:\s*var\(--progress-height\)/)
  })

  it('fills with the solid accent instead of a gradient', () => {
    const style = styleBlock()

    expect(style).toMatch(/background:\s*var\(--login-accent\)|mixins\.slider-fill/)
    expect(style).not.toContain('linear-gradient')
    expect(style).not.toContain('accent-gradient')
  })
})
