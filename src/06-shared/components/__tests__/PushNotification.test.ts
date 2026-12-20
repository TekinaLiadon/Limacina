import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import PushNotification from '../PushNotification.vue'

const notificationSource = readFileSync(
  join(process.cwd(), 'src/06-shared/components/PushNotification.vue'),
  'utf-8',
)
const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match) throw new Error(`Токен ${name} не найден в colors.scss`)
  return (match[1] ?? '').trim()
}

const styleBlock = (): string => {
  const start = notificationSource.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в PushNotification.vue')
  return notificationSource.slice(start)
}

const rootRule = (): string => {
  const match = styleBlock().match(/\.push-notification\s*\{([^}]*)\}/)
  if (!match) throw new Error('Правило .push-notification не найдено в PushNotification.vue')
  return match[1] ?? ''
}

const mountNotification = (props: Record<string, unknown> = {}) =>
  mount(PushNotification, {
    props: { message: 'Настройки сохранены', visible: true, ...props },
    attachTo: document.body,
  })

const root = (): HTMLElement | null =>
  document.body.querySelector<HTMLElement>('.push-notification')

const glyphs = (): NodeListOf<HTMLElement> =>
  document.body.querySelectorAll<HTMLElement>('.push-notification [aria-hidden="true"]')

const TONES: string[] = ['success', 'error', 'accent']

describe('PushNotification content', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('announces the message as a polite status region', () => {
    const wrapper = mountNotification()

    const element = root()
    expect(element).not.toBeNull()
    expect(element?.getAttribute('role')).toBe('status')
    expect(element?.getAttribute('aria-live')).toBe('polite')
    expect(element?.textContent).toContain('Настройки сохранены')

    wrapper.unmount()
  })

  it('renders nothing while not visible', () => {
    const wrapper = mountNotification({ visible: false })

    expect(root()).toBeNull()
    wrapper.unmount()
  })

  it('teleports the notification into the body', () => {
    const wrapper = mountNotification()

    expect(wrapper.find('.push-notification').exists()).toBe(false)
    expect(root()).not.toBeNull()
    wrapper.unmount()
  })

  it('keeps the neutral tone icon-free by default', () => {
    const wrapper = mountNotification()

    expect(glyphs()).toHaveLength(0)
    wrapper.unmount()
  })

  it('keeps the neutral tone icon-free when requested explicitly', () => {
    const wrapper = mountNotification({ tone: 'neutral' })

    expect(glyphs()).toHaveLength(0)
    wrapper.unmount()
  })

  it.each(TONES)('renders one decorative glyph for the %s tone', (tone) => {
    const wrapper = mountNotification({ tone })

    expect(glyphs()).toHaveLength(1)
    expect(glyphs()[0]?.getAttribute('aria-hidden')).toBe('true')
    wrapper.unmount()
  })

  it('paints the glyph accent by default and success or error per tone', () => {
    const source = styleBlock()

    expect(source.match(/&__glyph\s*\{([^}]*)\}/)?.[1] ?? '').toContain('color: var(--accent-text)')
    expect(source).toMatch(/&--success &__glyph\s*\{[^}]*color:\s*var\(--success\)/)
    expect(source).toMatch(/&--error &__glyph\s*\{[^}]*color:\s*var\(--error\)/)
  })
})

describe('PushNotification frame', () => {
  it('is 48 high and no wider than notification-max-width', () => {
    const rule = rootRule()

    expect(rule).toMatch(/(?:min-)?height:\s*var\(--control-height-lg\)/)
    expect(tokenValue('--control-height-lg')).toBe('48px')
    expect(rule).toContain('max-width: var(--notification-max-width)')
    expect(tokenValue('--notification-max-width')).toBe('360px')
  })

  it('draws the surface with radius-card, a border-subtle ring and a raised shadow', () => {
    const rule = rootRule()

    expect(rule).toContain('background: var(--surface-card)')
    expect(rule).toContain('border-radius: var(--radius-card)')
    expect(rule).toContain('var(--border-subtle)')
    expect(rule).toMatch(/box-shadow:[^;]*var\(--elevation-raised\)/)
  })

  it('reads the offsets from the global tokens so the shell can override them', () => {
    expect(colorsSource).toMatch(/--notification-offset-top:\s*var\(--space-16\);/)
    expect(colorsSource).toMatch(/--notification-offset-right:\s*var\(--space-16\);/)
    expect(styleBlock()).not.toContain(':root')
    expect(rootRule()).toContain('top: var(--notification-offset-top);')
    expect(rootRule()).toContain('right: var(--notification-offset-right);')
  })

  it('keeps the notification pinned to the top right corner', () => {
    expect(rootRule()).toContain('position: fixed')
  })

  it('builds the tone glyphs with the shared status-glyph mixin', () => {
    expect(styleBlock()).toMatch(/@include mixins\.status-glyph/)
  })

  it('marks the root with the requested tone so the glyph colour follows it', () => {
    for (const tone of TONES) {
      const wrapper = mountNotification({ tone })

      expect(root()?.classList.value, tone).toContain(tone)
      wrapper.unmount()
      document.body.innerHTML = ''
    }
  })

  it('keeps the text medium 14 in login-text-primary', () => {
    const source = styleBlock()

    expect(source).toMatch(/__text\s*\{[^}]*font-size:\s*var\(--text-body-sm\)/)
    expect(source).toMatch(/__text\s*\{[^}]*font-weight:\s*var\(--weight-medium\)/)
    expect(source).toMatch(/__text\s*\{[^}]*color:\s*var\(--login-text-primary\)/)
  })

  it('has no scoped style block', () => {
    expect(styleBlock()).not.toContain('scoped')
  })
})
