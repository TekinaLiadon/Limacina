import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import SettingsSection from '../SettingsSection.vue'

const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/settings/SettingsSection.vue'), 'utf-8')

const compiledStyle = (): string => {
  const block = /<style[^>]*>([\s\S]*?)<\/style>/.exec(source)?.[1]
  if (block === undefined) throw new Error('В SettingsSection.vue нет блока стилей')
  return compileString(block.replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] }).css
}

interface CssRule {
  selector: string
  declarations: Map<string, string>
}

const parseRules = (css: string): CssRule[] => {
  const parsed: CssRule[] = []
  for (const match of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const declarations = new Map<string, string>()
    for (const part of (match[2] ?? '').split(';')) {
      const separator = part.indexOf(':')
      if (separator < 0) continue
      const property = part.slice(0, separator).trim()
      const value = part.slice(separator + 1).trim()
      if (property !== '') declarations.set(property, value)
    }
    parsed.push({ selector: (match[1] ?? '').trim(), declarations })
  }
  return parsed
}

const declarationsOf = (css: string, selector: string): Map<string, string> => {
  const matching = parseRules(css).filter((rule) =>
    rule.selector.split(',').some((part) => part.trim() === selector),
  )
  if (matching.length === 0) throw new Error(`Правило ${selector} не найдено в скомпилированных стилях`)
  return new Map(matching.flatMap((rule) => [...rule.declarations]))
}

const mountSection = (storageKey = '') =>
  mount(SettingsSection, {
    props: { title: 'Чат', storageKey },
    slots: { default: '<div class="settings-section__probe">Поля</div>' },
  })

describe('SettingsSection', () => {
  afterEach((): void => {
    localStorage.clear()
    vi.useRealTimers()
  })

  it('collapses and expands the body through the head button', async () => {
    const wrapper = mountSection('game-chat')

    const head = wrapper.find('.settings-section__head')
    expect(head.attributes('aria-expanded')).toBe('true')

    await head.trigger('click')
    expect(head.attributes('aria-expanded')).toBe('false')
    expect(wrapper.find('.settings-section__body').classes()).toContain('settings-section__body--closed')
    expect(wrapper.find('.settings-section__inner').classes()).toContain('settings-section__inner--clip')
    expect(localStorage.getItem('limacina-section-game-chat')).toBe('0')

    await head.trigger('click')
    expect(head.attributes('aria-expanded')).toBe('true')
    expect(wrapper.find('.settings-section__body').classes()).not.toContain('settings-section__body--closed')
    expect(localStorage.getItem('limacina-section-game-chat')).toBe('1')

    wrapper.unmount()
  })

  it('restores the collapsed state and keeps the body clipped while the animation runs', async () => {
    localStorage.setItem('limacina-section-game-chat', '0')
    vi.useFakeTimers()
    const wrapper = mountSection('game-chat')
    await nextTick()

    expect(wrapper.find('.settings-section__head').attributes('aria-expanded')).toBe('false')
    expect(wrapper.find('.settings-section__inner').classes()).toContain('settings-section__inner--clip')

    await wrapper.find('.settings-section__head').trigger('click')
    expect(wrapper.find('.settings-section__inner').classes()).toContain('settings-section__inner--clip')

    vi.advanceTimersByTime(400)
    await nextTick()
    expect(wrapper.find('.settings-section__inner').classes()).not.toContain('settings-section__inner--clip')

    wrapper.unmount()
  })

  it('renders a plain title without a toggle when no storage key is given', () => {
    const wrapper = mountSection()

    expect(wrapper.find('.settings-section__head').exists()).toBe(false)
    expect(wrapper.find('.settings-section__body').classes()).not.toContain('settings-section__body--closed')
    expect(wrapper.find('.settings-section__probe').exists()).toBe(true)

    wrapper.unmount()
  })

  it('resets min-height only while the body is clipped so WebKit does not keep a stale track height', async () => {
    const css = compiledStyle()
    const base = declarationsOf(css, '.settings-section__inner')
    const clip = declarationsOf(css, '.settings-section__inner--clip')

    expect(base.has('min-height')).toBe(false)
    expect(clip.get('overflow')).toBe('hidden')
    expect(clip.get('min-height')).toMatch(/^0(?:px)?$/)

    const wrapper = mountSection('game-chat')
    expect(wrapper.find('.settings-section__inner').classes()).not.toContain('settings-section__inner--clip')

    await wrapper.find('.settings-section__head').trigger('click')
    expect(wrapper.find('.settings-section__inner').classes()).toContain('settings-section__inner--clip')

    wrapper.unmount()
  })
})
