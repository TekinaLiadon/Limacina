import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Preloader from '../Preloader.vue'

const preloaderSource = readFileSync(
  join(process.cwd(), 'src/06-shared/components/Preloader.vue'),
  'utf-8',
)

const styleBlock = (): string => {
  const start = preloaderSource.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в Preloader.vue')
  return preloaderSource.slice(start)
}

const rootRule = (): string => {
  const match = styleBlock().match(/\.preloader\s*\{([^}]*)\}/)
  if (!match) throw new Error('Правило .preloader не найдено в Preloader.vue')
  return match[1] ?? ''
}

describe('Preloader', () => {
  it('announces the loading text as a polite status region', () => {
    const wrapper = mount(Preloader, { props: { text: 'Загрузка скина...' } })
    const root = wrapper.find('.preloader')

    expect(root.attributes('role')).toBe('status')
    expect(root.attributes('aria-live')).toBe('polite')
    expect(root.find('.preloader__text').text()).toBe('Загрузка скина...')

    wrapper.unmount()
  })

  it('keeps the default loading text and the local modifier', () => {
    const wrapper = mount(Preloader, { props: { local: true } })

    expect(wrapper.find('.preloader--local').exists()).toBe(true)
    expect(wrapper.find('.preloader__text').text()).toBe('Получение данных')

    wrapper.unmount()
  })

  it('hides the decorative spinner from the screen reader', () => {
    const wrapper = mount(Preloader)

    expect(wrapper.find('.preloader__spinner').attributes('aria-hidden')).toBe('true')
    expect(wrapper.find('img').exists()).toBe(false)

    wrapper.unmount()
  })

  it('fills the viewport on app-bg and switches the local variant to login-bg-form', () => {
    const rule = rootRule()

    expect(rule).toContain('position: fixed')
    expect(rule).toContain('inset: 0')
    expect(rule).toContain('background: var(--app-bg)')
    expect(styleBlock()).toMatch(/&--local\s*\{[^}]*background:\s*var\(--login-bg-form\)/)
  })

  it('draws the spinner from the preloader and accent tokens', () => {
    const spinner = styleBlock().match(/&__spinner\s*\{([^}]*)\}/)?.[1] ?? ''

    expect(spinner).toContain('width: var(--preloader-size)')
    expect(spinner).toContain('height: var(--preloader-size)')
    expect(spinner).toContain('border: var(--preloader-thickness) solid var(--border-strong)')
    expect(spinner).toContain('border-top-color: var(--login-accent)')
    expect(spinner).toContain('animation: preloader-spin var(--duration-spin) linear infinite')
  })

  it('puts the caption text 20 below the spinner', () => {
    const rule = rootRule()
    const text = styleBlock().match(/&__text\s*\{([^}]*)\}/)?.[1] ?? ''

    expect(rule).toContain('gap: var(--space-20)')
    expect(text).toContain('font-size: var(--text-caption)')
    expect(text).toContain('line-height: var(--leading-caption)')
    expect(text).not.toMatch(/@include mixins\.eyebrow/)
    expect(text).not.toContain('text-transform')
  })
})
