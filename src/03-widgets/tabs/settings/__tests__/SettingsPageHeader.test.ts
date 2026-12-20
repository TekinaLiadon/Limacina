import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import SettingsPageHeader from '../SettingsPageHeader.vue'
import SettingsSection from '../SettingsSection.vue'

const settingsDir = join(process.cwd(), 'src/03-widgets/tabs/settings')
const sectionSource = readFileSync(join(settingsDir, 'SettingsSection.vue'), 'utf-8')
const mixinsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')

const block = (source: string, selector: string): string => {
  const start = source.indexOf(selector)
  if (start < 0) return ''
  const open = source.indexOf('{', start)
  if (open < 0) return ''
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    const char = source[index]
    if (char === '{') depth += 1
    if (char === '}') depth -= 1
    if (depth === 0) return source.slice(open + 1, index)
  }
  return ''
}

const mountHeader = (
  props: { title?: string; subtitle?: string } = {},
  actions = '',
) =>
  mount(SettingsPageHeader, {
    props,
    slots: actions === '' ? {} : { actions },
  })

const mountSection = (options: {
  title?: string
  storageKey?: string
  variant?: 'danger'
  slot?: string
} = {}) =>
  mount(SettingsSection, {
    props: {
      title: options.title ?? 'Чат',
      storageKey: options.storageKey ?? '',
      ...(options.variant === undefined ? {} : { variant: options.variant }),
    },
    slots: { default: options.slot ?? '<div class="probe-row">Поля</div>' },
  })

describe('SettingsPageHeader', () => {
  it('shows the title and subtitle and puts the actions on the title line', () => {
    const wrapper = mountHeader(
      { title: 'Лаунчер', subtitle: 'Настройки лаунчера' },
      '<button class="probe-action" type="button">Проверить</button>',
    )

    const title = wrapper.find('h2')
    expect(title.exists()).toBe(true)
    expect(title.text()).toContain('Лаунчер')

    const subtitle = wrapper.find('.settings-page-header__subtitle')
    expect(subtitle.exists()).toBe(true)
    expect(subtitle.text()).toBe('Настройки лаунчера')

    const actions = wrapper.find('.settings-page-header__actions')
    expect(actions.exists()).toBe(true)
    expect(actions.find('.probe-action').exists()).toBe(true)
    expect(title.element.compareDocumentPosition(actions.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    wrapper.unmount()
  })

  it('keeps only the title when the subtitle is empty', () => {
    const wrapper = mountHeader({ title: 'Лаунчер' })

    expect(wrapper.find('h2').text()).toContain('Лаунчер')
    expect(wrapper.find('.settings-page-header__subtitle').exists()).toBe(false)

    wrapper.unmount()
  })

  it('renders nothing without a title', () => {
    const wrapper = mountHeader({ subtitle: 'Настройки лаунчера' })

    expect(wrapper.find('.settings-page-header').exists()).toBe(false)
    expect(wrapper.find('h2').exists()).toBe(false)
    expect(wrapper.text()).toBe('')

    wrapper.unmount()
  })
})

describe('SettingsSection card', () => {
  afterEach((): void => {
    localStorage.clear()
  })

  it('keeps the collapse button inside the card heading and points it at the body', () => {
    const wrapper = mountSection({ storageKey: 'game-chat' })

    const heading = wrapper.find('h3')
    expect(heading.exists()).toBe(true)
    expect(heading.text()).toContain('Чат')

    const button = heading.find('button.settings-section__head')
    expect(button.exists()).toBe(true)
    expect(button.attributes('aria-expanded')).toBe('true')

    const controls = button.attributes('aria-controls') ?? ''
    expect(controls).not.toBe('')
    expect(wrapper.find(`#${controls}`).classes()).toContain('settings-section__body')

    wrapper.unmount()
  })

  it('renders a plain heading without a button when the section is not collapsible', () => {
    const wrapper = mountSection()

    const heading = wrapper.find('h3')
    expect(heading.exists()).toBe(true)
    expect(heading.text()).toBe('Чат')
    expect(heading.find('button').exists()).toBe(false)

    wrapper.unmount()
  })

  it('wraps every row of the body and leaves an empty section without rows', () => {
    const wrapper = mountSection({
      storageKey: 'game-chat',
      slot: '<div class="probe-row">A</div><div class="probe-row">B</div><div class="probe-row">C</div>',
    })

    const rows = wrapper.findAll('.settings-section__inner > *')
    expect(rows).toHaveLength(3)
    rows.forEach((row) => {
      expect(row.classes()).not.toContain('probe-row')
      expect(row.find('.probe-row').exists()).toBe(true)
    })

    wrapper.unmount()

    const empty = mountSection({ storageKey: 'game-chat', slot: '' })
    expect(empty.findAll('.settings-section__inner > *')).toHaveLength(0)
    empty.unmount()
  })

  it('separates rows with a top border that skips the first row', () => {
    const card = block(sectionSource, '.settings-section')
    const divider = /([^{}]*)\{[^{}]*border-(?:top|block-start):\s*1px solid var\(--border-subtle\)[^{}]*\}/.exec(card)

    expect(divider).not.toBeNull()
    expect(divider?.[1] ?? '').toMatch(/(?:not\(:first-child\)|\+\s*&|~\s*&|:first-child\s*\+)/)
  })

  it('takes the card surface, radius, shadow, border and padding from the design tokens', () => {
    const cardMixin = block(mixinsSource, '@mixin settings-card')

    expect(cardMixin).toMatch(/background:\s*var\(--surface-card\)/)
    expect(cardMixin).toMatch(/border-radius:\s*var\(--radius-card\)/)
    expect(cardMixin).toMatch(/box-shadow:[^;]*var\(--elevation-card\)/)
    expect(cardMixin).toMatch(/border:[^;]*var\(--border-subtle\)/)
    expect(cardMixin).toMatch(/padding:[^;]*(?:var\(--space-20\)|var\(--card-padding\))/)
  })

  it('sets the card heading in the heading typography instead of the eyebrow', () => {
    const title = block(sectionSource, '&__title')

    expect(title).toMatch(/font-size:\s*var\(--text-heading-xs\)/)
    expect(title).toMatch(/line-height:\s*var\(--leading-heading-xs\)/)
    expect(title).toMatch(/font-weight:\s*var\(--weight-semibold\)/)
    expect(title).toMatch(/font-family:\s*var\(--font-display\)/)
    expect(title).toMatch(/color:\s*var\(--login-text-primary\)/)
    expect(title).not.toContain('mixins.eyebrow')
  })
})

describe('SettingsSection danger variant', () => {
  const slot = '<button class="probe-danger" type="button">Удалить</button>'

  afterEach((): void => {
    localStorage.clear()
  })

  it('marks the danger section for the screen reader', () => {
    const wrapper = mountSection({ title: 'Опасная зона', storageKey: 'project-danger', variant: 'danger', slot })

    const root = wrapper.find('.settings-section')
    expect(root.attributes('aria-label') ?? '').toMatch(/опасн/i)
    expect(root.classes().some((name) => name.includes('danger')) || root.attributes('data-variant') === 'danger').toBe(true)
    expect(wrapper.find('.probe-danger').exists()).toBe(true)

    wrapper.unmount()
  })

  it('leaves the same rows unmarked in a normal section', () => {
    const wrapper = mountSection({ title: 'Опасная зона', storageKey: 'project-danger', slot })

    const root = wrapper.find('.settings-section')
    expect(root.attributes('aria-label')).toBeUndefined()
    expect(root.classes().some((name) => name.includes('danger')) || root.attributes('data-variant') === 'danger').toBe(false)
    expect(wrapper.find('.probe-danger').exists()).toBe(true)

    wrapper.unmount()
  })

  it('paints the danger heading with the error color', () => {
    const dangerWindows = [...sectionSource.matchAll(/danger/g)].map((match) =>
      sectionSource.slice(match.index ?? 0, (match.index ?? 0) + 600),
    )

    expect(dangerWindows.some((window) => /color:\s*var\(--error\)/.test(window))).toBe(true)
  })
})
