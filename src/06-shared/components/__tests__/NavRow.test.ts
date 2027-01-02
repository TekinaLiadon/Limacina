import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import type { IconType } from '@/06-shared/types'
import NavRow from '../NavRow.vue'

interface RowProps {
  label: string
  icon?: IconType
  active?: boolean
  nested?: boolean
  column?: boolean
  badgeCount?: number
  locked?: boolean
  lockReason?: string
}

interface FlatRule {
  selector: string
  body: string
}

const NAV_ROW_PATH = 'src/06-shared/components/NavRow.vue'

const navRowSource = readFileSync(join(process.cwd(), NAV_ROW_PATH), 'utf-8')

const styleSource = (): string => navRowSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const resolveSelector = (raw: string, parent: string): string => {
  const selector = raw.trim()
  if (!selector) return parent
  if (selector.includes('&')) return selector.split('&').join(parent)
  return parent ? `${parent} ${selector}` : selector
}

const flattenRules = (source: string): FlatRule[] => {
  const rules: FlatRule[] = []
  const stack: string[] = []
  let buffer = ''
  let index = 0

  const top = (): string => stack[stack.length - 1] ?? ''

  const flush = (): void => {
    const body = buffer.trim()
    const parent = top()
    if (body && parent) rules.push({ selector: parent, body })
    buffer = ''
  }

  while (index < source.length) {
    const char = source[index]
    if (char === '{') {
      stack.push(resolveSelector(buffer, top()))
      buffer = ''
    } else if (char === '}') {
      flush()
      stack.pop()
    } else if (char === ';') {
      buffer += char
      flush()
    } else {
      buffer += char
    }
    index += 1
  }
  return rules
}

const rules = (): FlatRule[] => flattenRules(styleSource())

const joined = (predicate: (selector: string) => boolean): string =>
  rules()
    .filter((rule) => predicate(rule.selector))
    .map((rule) => rule.body)
    .join(' ')

const declaration = (body: string, name: string): string | undefined =>
  body
    .split(';')
    .map((part) => part.trim())
    .find((part) => part.startsWith(`${name}:`))
    ?.slice(name.length + 1)
    .trim()

const isBaseClass = (selector: string, className: string): boolean =>
  selector.endsWith(className) && !selector.includes(':') && !selector.includes('--')

const hasModifier = (modifier: string) => (selector: string): boolean =>
  selector.includes(`.nav-row${modifier}`)

const hasPart = (part: string) => (selector: string): boolean =>
  selector.includes(`.nav-row__${part}`)

const mountRow = (overrides: Partial<RowProps> = {}) =>
  mount(NavRow, {
    props: { label: 'Аккаунты', icon: 'home', ...overrides } as never,
  })

const pressNativeKey = async (wrapper: ReturnType<typeof mountRow>, key: string): Promise<void> => {
  const row = wrapper.find('.nav-row')
  const keydown = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
  row.element.dispatchEvent(keydown)
  await nextTick()
  if (keydown.defaultPrevented) return
  if (key === ' ') row.element.dispatchEvent(new KeyboardEvent('keyup', { key, bubbles: true }))
  row.element.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
  await nextTick()
}

describe('NavRow layout and markup', () => {
  it('TC-7: roots the row in a native button with the nav-row block', () => {
    const row = mountRow().find('.nav-row')

    expect(row.element.tagName).toBe('BUTTON')
    expect(row.attributes('type')).toBe('button')
  })

  it('TC-7: sets the main row height and the 32px capsule from navigation tokens', () => {
    const row = joined((selector) => selector.endsWith('.nav-row') && !selector.includes(':'))
    const cap = joined((selector) => isBaseClass(selector, '.nav-row__cap'))

    expect(row).toContain('var(--nav-row-height)')
    expect(row).toContain('--nav-row-offset: calc(var(--space-12) + var(--space-2))')
    expect(cap).toContain('var(--nav-cap-size)')
    expect(cap).toContain('calc(var(--radius-card) + 1px)')
    expect(cap).toContain('margin-left: var(--nav-row-offset)')
  })

  it('TC-7: gives the nested row its own height and the 26px offset', () => {
    const nested = joined(hasModifier('--nested'))

    expect(nested).toContain('var(--nav-row-height-nested)')
    expect(nested).toContain('--nav-row-offset: calc(var(--space-24) + var(--space-2))')
    expect(nested).not.toContain('margin-left')
    expect(mountRow({ nested: true }).find('.nav-row').classes()).toContain('nav-row--nested')
  })

  it('TC-7: keeps the icon at 18 and the label on one ellipsized line', () => {
    const icon = joined((selector) => selector.includes('.nav-row__cap') || selector.includes('.nav-row__icon'))
    const label = joined(hasPart('label'))

    expect(icon).toContain('var(--icon-size)')
    expect(label).toContain('var(--text-body-sm)')
    expect(label).toContain('var(--leading-button)')
    expect(label).toContain('var(--weight-regular)')
    expect(label).toContain('white-space: nowrap')
    expect(label).toContain('text-overflow: ellipsis')
    expect(label).toContain('overflow: hidden')
  })

  it('TC-7: renders the capsule with a hidden icon and the label text', () => {
    const wrapper = mountRow()
    const cap = wrapper.find('.nav-row__cap')

    expect(cap.exists()).toBe(true)
    expect(cap.find('svg.icon').exists()).toBe(true)
    expect(cap.find('svg.icon').attributes('aria-hidden')).toBe('true')
    expect(wrapper.find('.nav-row__label').text()).toBe('Аккаунты')
  })
})

describe('NavRow states', () => {
  it('TC-8: rests the capsule on surface-light and the text on the secondary color', () => {
    const cap = joined((selector) => isBaseClass(selector, '.nav-row__cap'))
    const text = joined((selector) => isBaseClass(selector, '.nav-row') || isBaseClass(selector, '.nav-row__label'))

    expect(cap).toContain('var(--surface-light)')
    expect(text).toContain('var(--login-text-secondary)')
  })

  it('TC-8: hover moves the row and the capsule to the hover surfaces and the primary text', () => {
    const hover = joined((selector) => selector.includes(':hover'))

    expect(hover).toContain('var(--surface-light)')
    expect(hover).toContain('var(--surface-hover)')
    expect(hover).toContain('var(--login-text-primary)')
  })

  it('TC-8: the active capsule is filled with the accent, a highlight and the small shadow', () => {
    const active = joined(hasModifier('--active'))

    expect(active).toContain('var(--login-accent)')
    expect(active).toContain('var(--text-on-accent)')
    expect(active).toContain('var(--login-text-primary)')
    expect(active).toContain('var(--elevation-small)')
    expect(active).toContain('var(--elevation-highlight)')
  })

  it('TC-17: styles the badge as a round count chip of 20', () => {
    const badge = joined(hasPart('badge'))

    expect(badge).toMatch(/badge-count|--badge-size|20px/)
  })

  it('TC-17: shows the numeric badge only when badgeCount is above zero', () => {
    expect(mountRow().find('.nav-row__badge').exists()).toBe(false)
    expect(mountRow({ badgeCount: 0 }).find('.nav-row__badge').exists()).toBe(false)

    const badge = mountRow({ badgeCount: 3 }).find('.nav-row__badge')
    expect(badge.exists()).toBe(true)
    expect(badge.text()).toBe('3')
  })

  it('TC-17: places the numeric badge after the label', () => {
    const wrapper = mountRow({ badgeCount: 2 })
    const children = Array.from(wrapper.find('.nav-row').element.children)
    const badge = wrapper.find('.nav-row__badge')

    expect(badge.exists()).toBe(true)
    if (!badge.exists()) return
    expect(children.indexOf(wrapper.find('.nav-row__label').element))
      .toBeLessThan(children.indexOf(badge.element))
  })

  it('TC-8: fades the locked row to 0.4', () => {
    expect(joined(hasModifier('--locked'))).toMatch(/opacity:\s*0?\.4\b/)
    expect(mountRow({ locked: true }).find('.nav-row').classes()).toContain('nav-row--locked')
  })
})

describe('NavRow activation and aria', () => {
  it('TC-9: marks the active row with aria-current page', () => {
    const active = mountRow({ active: true }).find('.nav-row')
    const idle = mountRow().find('.nav-row')

    expect(active.classes()).toContain('nav-row--active')
    expect(active.attributes('aria-current')).toBe('page')
    expect(idle.attributes('aria-current')).toBeUndefined()
  })

  it('TC-9: emits select on click', async () => {
    const wrapper = mountRow()

    await wrapper.find('.nav-row').trigger('click')

    expect(wrapper.emitted('select')).toHaveLength(1)
  })

  it('TC-9: activates on Enter and Space through the native button', async () => {
    for (const key of ['Enter', ' ']) {
      const wrapper = mountRow()

      await pressNativeKey(wrapper, key)

      expect(wrapper.emitted('select'), key).toHaveLength(1)
    }
  })

  it('TC-9: a locked row stays in the accessibility tree but never activates', async () => {
    const wrapper = mountRow({ locked: true, lockReason: 'Нет соединения' })
    const row = wrapper.find('.nav-row')

    expect(row.attributes('aria-disabled')).toBe('true')
    expect(row.attributes('disabled')).toBeUndefined()

    await row.trigger('click')
    await pressNativeKey(wrapper, 'Enter')
    await pressNativeKey(wrapper, ' ')

    expect(wrapper.emitted('select')).toBeUndefined()
  })

  it('TC-9: an unlocked row carries no lock attributes', () => {
    const row = mountRow().find('.nav-row')

    expect(row.attributes('aria-disabled')).toBeUndefined()
    expect(row.attributes('aria-label')).toBeUndefined()
    expect(row.attributes('tabindex')).toBeUndefined()
  })

  it('TC-9: exposes the lock reason only through the accessible name without a tooltip', () => {
    const wrapper = mountRow({ locked: true, lockReason: 'Нет соединения' })
    const row = wrapper.find('.nav-row')

    expect(row.attributes('aria-label')).toBe('Аккаунты: Нет соединения')
    expect(wrapper.find('.tooltip').exists()).toBe(false)
    expect(wrapper.find('.tooltip__bubble').exists()).toBe(false)
  })
})

describe('NavRow focus ring', () => {
  it('TC-42: draws the accent ring with the focus-ring offset only for focus-visible', () => {
    const focusVisible = joined((selector) => selector.includes(':focus-visible'))
    const alwaysOnFocus = rules().filter(
      (rule) => rule.selector.includes(':focus') && !rule.selector.includes('focus-visible'),
    )

    expect(focusVisible).toMatch(/outline:\s*(var\(--focus-ring\)|2px solid var\(--accent-text\))/)
    expect(focusVisible).toContain('outline-offset: var(--focus-ring-offset)')
    for (const rule of alwaysOnFocus) {
      expect(declaration(rule.body, 'outline'), rule.selector).toBeUndefined()
    }
  })

  it('TC-42: keeps the ring in the active state without dropping the accent fill', () => {
    const active = joined(hasModifier('--active'))

    expect(active).not.toContain('outline: none')
    expect(active).toContain('var(--login-accent)')
  })

  it('TC-42: keeps the ring in the active and locked states', () => {
    const suppressed = rules().filter(
      (rule) =>
        (rule.selector.includes('.nav-row--active') || rule.selector.includes('.nav-row--locked')) &&
        declaration(rule.body, 'outline') !== undefined,
    )

    expect(suppressed).toEqual([])
  })

  it('TC-42: the locked row stays out of the Tab order', () => {
    const row = mountRow({ locked: true, lockReason: 'Нет соединения' }).find('.nav-row')

    expect(row.attributes('tabindex')).toBe('-1')
  })
})

describe('NavRow slots and column modifier', () => {
  it('renders the leading slot instead of the icon capsule', () => {
    const wrapper = mount(NavRow, {
      props: { label: 'Ник', icon: 'home' },
      slots: { leading: '<img class="row-avatar" src="avatar.png" alt="">' },
    })

    expect(wrapper.find('.nav-row__leading').exists()).toBe(true)
    expect(wrapper.find('.nav-row__leading .row-avatar').exists()).toBe(true)
    expect(wrapper.find('.nav-row__cap').exists()).toBe(false)
    expect(wrapper.find('.nav-row__label').text()).toBe('Ник')
  })

  it('omits the capsule when neither the icon nor the leading slot is given', () => {
    const wrapper = mount(NavRow, { props: { label: 'Без иконки' } })

    expect(wrapper.find('.nav-row__cap').exists()).toBe(false)
    expect(wrapper.find('.nav-row__leading').exists()).toBe(false)
    expect(wrapper.find('.nav-row__label').text()).toBe('Без иконки')
  })

  it('renders the trailing slot after the label and the badge', () => {
    const wrapper = mount(NavRow, {
      props: { label: 'Аккаунт', icon: 'home', badgeCount: 2 },
      slots: { trailing: '<span class="row-action">×</span>' },
    })
    const children = Array.from(wrapper.find('.nav-row').element.children)
    const trailing = wrapper.find('.nav-row__trailing')

    expect(trailing.exists()).toBe(true)
    expect(trailing.find('.row-action').exists()).toBe(true)
    expect(children.indexOf(trailing.element)).toBeGreaterThan(children.indexOf(wrapper.find('.nav-row__badge').element))
  })

  it('adds the column modifier class and stacks the row vertically', () => {
    const wrapper = mountRow({ column: true })
    const column = joined(hasModifier('--column'))
    const columnCap = joined((selector) => selector.includes('.nav-row--column') && selector.includes('.nav-row__cap'))

    expect(wrapper.find('.nav-row').classes()).toContain('nav-row--column')
    expect(column).toContain('flex-direction: column')
    expect(column).toContain('align-items: center')
    expect(column).toContain('justify-content: center')
    expect(column).toContain('gap: var(--space-4)')
    expect(column).toContain('min-height: var(--nav-row-height)')
    expect(columnCap).toContain('margin-left: 0')
  })

  it('places the badge over the column row in the corner', () => {
    const badge = joined((selector) => selector.includes('.nav-row--column') && selector.includes('.nav-row__badge'))

    expect(badge).toContain('position: absolute')
    expect(badge).toContain('right: var(--space-8)')
    expect(badge).toContain('margin-left: 0')
  })

  it('keeps select, aria-current and the lock contract with the slots', async () => {
    const wrapper = mount(NavRow, {
      props: { label: 'Аккаунт', active: true, locked: true, lockReason: 'Нет соединения' },
      slots: { leading: '<span class="row-avatar" />', trailing: '<span class="row-action" />' },
    })
    const row = wrapper.find('.nav-row')

    expect(row.attributes('aria-current')).toBe('page')
    expect(row.attributes('aria-disabled')).toBe('true')
    expect(row.attributes('aria-label')).toBe('Аккаунт: Нет соединения')

    await row.trigger('click')

    expect(wrapper.emitted('select')).toBeUndefined()
  })

  it('still emits select from a slotted enabled row', async () => {
    const wrapper = mount(NavRow, {
      props: { label: 'Аккаунт' },
      slots: { leading: '<span class="row-avatar" />', trailing: '<span class="row-action" />' },
    })

    await wrapper.find('.nav-row').trigger('click')

    expect(wrapper.emitted('select')).toHaveLength(1)
  })
})
