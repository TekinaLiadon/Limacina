import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Skeleton from '../Skeleton.vue'

const componentSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Skeleton.vue'), 'utf-8')

const styleBlock = (): string => componentSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

describe('TC-27 Skeleton variants', () => {
  it.each(['line', 'list-item', 'card'] as const)('keeps the %s variant', (variant) => {
    const wrapper = mount(Skeleton, { props: { variant } })

    expect(wrapper.classes()).toContain(`skeleton--${variant}`)

    wrapper.unmount()
  })

  it('stays decorative for the screen reader', () => {
    const wrapper = mount(Skeleton)

    expect(wrapper.attributes('aria-hidden')).toBe('true')

    wrapper.unmount()
  })

  it('keeps the props consumers pass', () => {
    const wrapper = mount(Skeleton, {
      props: { variant: 'list-item', lines: 3, iconShape: 'square', width: '120px', flat: true, size: 'sm' },
    })

    expect(wrapper.findAll('.skeleton__line')).toHaveLength(3)
    expect(wrapper.find('.skeleton__icon--square').exists()).toBe(true)
    expect(wrapper.attributes('style')).toContain('width: 120px')
    expect(wrapper.classes()).toContain('skeleton--flat')
    expect(wrapper.classes()).toContain('skeleton--sm')

    wrapper.unmount()
  })
})

describe('TC-27 Skeleton look', () => {
  it('fades to 0.6', () => {
    expect(styleBlock()).toMatch(/opacity:\s*0\.6/)
  })

  it('draws the line on surface-subtle with the subtle ring and the badge radius', () => {
    const style = styleBlock()

    expect(style).toMatch(/background:\s*var\(--surface-subtle\)/)
    expect(style).toContain('var(--border-subtle)')
    expect(style).toMatch(/border-radius:\s*var\(--radius-badge\)/)
  })

  it('gives the square icon shape the card radius', () => {
    expect(styleBlock()).toMatch(/--square[\s\S]{0,120}?var\(--radius-card\)/)
  })
})
