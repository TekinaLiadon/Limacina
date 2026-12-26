import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import ConfirmPopup from '../ConfirmPopup.vue'
import PopupShell from '../PopupShell.vue'
import { vFocus } from '@/06-shared'

const popupSource = readFileSync(
  join(process.cwd(), 'src/06-shared/components/ConfirmPopup.vue'),
  'utf-8',
)

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const styleBlock = (): string => {
  const start = popupSource.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в ConfirmPopup.vue')
  return popupSource.slice(start)
}

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match) throw new Error(`Токен ${name} не найден в colors.scss`)
  return (match[1] ?? '').trim()
}

const ruleBody = (selector: RegExp): string => {
  const source = styleBlock()
  const match = selector.exec(source)
  if (!match) throw new Error(`Правило ${selector} не найдено в ConfirmPopup.vue`)
  const open = source.indexOf('{', match.index)
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1
    if (source[index] === '}') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, index)
    }
  }
  throw new Error(`Правило ${selector} не закрыто`)
}

const topLevelDeclarations = (body: string): string => {
  let result = ''
  let depth = 0
  for (const char of body) {
    if (char === '{') {
      depth += 1
      continue
    }
    if (char === '}') {
      depth -= 1
      continue
    }
    if (depth === 0) result += char
  }
  return result
}

const mountPopup = (props: Record<string, unknown> = {}) =>
  mount(ConfirmPopup, {
    props: { message: 'Удалить файл?', visible: true, ...props },
    attachTo: document.body,
    global: { directives: { focus: vFocus } },
  })

const panel = (): HTMLElement | null =>
  document.body.querySelector<HTMLElement>('.confirm-popup')

const buttons = (): HTMLElement[] =>
  [...document.body.querySelectorAll<HTMLElement>('.confirm-popup__btn')]

const click = (element: HTMLElement | undefined): void => {
  element?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
}

describe('ConfirmPopup naming', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('names the dialog with its message when there is no title', async () => {
    const wrapper = mountPopup()
    await nextTick()

    const dialog = panel()
    expect(dialog).not.toBeNull()
    expect(dialog?.getAttribute('role')).toBe('dialog')
    expect(dialog?.getAttribute('aria-modal')).toBe('true')

    const labelledby = dialog?.getAttribute('aria-labelledby') ?? ''
    expect(labelledby).not.toBe('')
    expect(document.getElementById(labelledby)?.textContent).toBe('Удалить файл?')

    wrapper.unmount()
  })

  it('names the dialog with the title when it is passed and keeps the message', async () => {
    const wrapper = mountPopup({ title: 'Удаление' })
    await nextTick()

    const labelledby = panel()?.getAttribute('aria-labelledby') ?? ''
    expect(labelledby).not.toBe('')
    expect(document.getElementById(labelledby)?.textContent).toBe('Удаление')
    expect(panel()?.textContent).toContain('Удалить файл?')

    wrapper.unmount()
  })

  it('renders the title with the heading style and the message as body text', async () => {
    const wrapper = mountPopup({ title: 'Удаление' })
    await nextTick()

    expect(panel()?.querySelector('.confirm-popup__title')?.textContent).toBe('Удаление')
    expect(panel()?.querySelector('.confirm-popup__message')?.textContent).toBe('Удалить файл?')

    wrapper.unmount()
  })
})

describe('ConfirmPopup placement', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('renders the dialog inside the dimming overlay that centers it', async () => {
    const wrapper = mountPopup()
    await nextTick()

    const overlay = document.body.querySelector('.popup-shell__overlay')
    expect(overlay).not.toBeNull()
    expect(overlay?.querySelector('.confirm-popup')).not.toBeNull()

    wrapper.unmount()
  })
})

describe('ConfirmPopup actions', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('puts Нет quiet on the left and Да primary on the right', async () => {
    const wrapper = mountPopup()
    await nextTick()

    const [first, second] = buttons()
    expect(first?.textContent?.trim()).toBe('Нет')
    expect(first?.classList.contains('btn-quiet')).toBe(true)
    expect(second?.textContent?.trim()).toBe('Да')
    expect(second?.classList.contains('btn-primary')).toBe(true)

    wrapper.unmount()
  })

  it('emits confirm from Да and cancel from Нет', async () => {
    const wrapper = mountPopup()
    await nextTick()

    const [no, yes] = buttons()
    click(no)
    click(yes)
    await nextTick()

    expect(wrapper.emitted('confirm')).toHaveLength(1)
    expect(wrapper.emitted('cancel')).toHaveLength(1)

    wrapper.unmount()
  })

  it('takes custom labels for both buttons', async () => {
    const wrapper = mountPopup({ confirmLabel: 'Удалить', cancelLabel: 'Отмена' })
    await nextTick()

    const [first, second] = buttons()
    expect(first?.textContent?.trim()).toBe('Отмена')
    expect(second?.textContent?.trim()).toBe('Удалить')

    wrapper.unmount()
  })

  it('turns Да into the danger button with the danger tone', async () => {
    const wrapper = mountPopup({ tone: 'danger' })
    await nextTick()

    const [, yes] = buttons()
    expect(yes?.classList.contains('btn-danger')).toBe(true)
    expect(yes?.classList.contains('btn-primary')).toBe(false)

    wrapper.unmount()
  })

  it('emits cancel on Escape while visible', async () => {
    const wrapper = mountPopup()
    await nextTick()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))

    expect(wrapper.emitted('cancel')).toHaveLength(1)
    wrapper.unmount()
  })

  it('ignores Escape while hidden', async () => {
    const wrapper = mountPopup({ visible: false })

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))

    expect(wrapper.emitted('cancel')).toBeUndefined()
    wrapper.unmount()
  })

  it('emits cancel on an overlay click but not on a panel click', async () => {
    const wrapper = mountPopup()
    await nextTick()

    panel()?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    expect(wrapper.emitted('cancel')).toBeUndefined()

    document.body
      .querySelector('.popup-shell__overlay')
      ?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    expect(wrapper.emitted('cancel')).toHaveLength(1)

    wrapper.unmount()
  })

  it('moves the focus inside the dialog when it opens', async () => {
    const wrapper = mountPopup()
    await nextTick()

    expect(panel()?.contains(document.activeElement)).toBe(true)

    wrapper.unmount()
  })

  it('keeps Tab and Shift+Tab inside the dialog', async () => {
    const wrapper = mountPopup()
    await nextTick()

    const [first] = buttons()
    first?.focus()
    const backward = new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true })
    first?.dispatchEvent(backward)
    expect(backward.defaultPrevented).toBe(true)
    expect(panel()?.contains(document.activeElement)).toBe(true)

    const all = buttons()
    const last = all[all.length - 1]
    last?.focus()
    const forward = new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true })
    last?.dispatchEvent(forward)
    expect(forward.defaultPrevented).toBe(true)
    expect(panel()?.contains(document.activeElement)).toBe(true)

    wrapper.unmount()
  })

  it('returns the focus to the button that opened the dialog', async () => {
    const opener = document.body.appendChild(document.createElement('button'))
    const wrapper = mountPopup({ visible: false })
    opener.focus()

    await wrapper.setProps({ visible: true })
    await nextTick()
    await nextTick()

    await wrapper.setProps({ visible: false })
    await nextTick()
    await nextTick()

    expect(document.activeElement).toBe(opener)

    wrapper.unmount()
    opener.remove()
  })
})

describe('ConfirmPopup nested layers TC-2', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  const patchVisible = (): void => {
    document.querySelectorAll<HTMLElement>('button').forEach((element) => {
      Object.defineProperty(element, 'offsetParent', { configurable: true, value: document.body })
    })
  }

  const pressTab = (shift: boolean): KeyboardEvent => {
    const event = new KeyboardEvent('keydown', {
      key: 'Tab',
      shiftKey: shift,
      bubbles: true,
      cancelable: true,
    })
    const shim = (e: KeyboardEvent): void => {
      if (e !== event || e.defaultPrevented) return
      const focusables = [...document.body.querySelectorAll<HTMLElement>('button:not([disabled])')]
      const current = document.activeElement instanceof HTMLElement ? document.activeElement : null
      const index = current ? focusables.indexOf(current as HTMLElement) : -1
      if (index === -1) return
      const next = shift ? focusables[index - 1] : focusables[index + 1]
      next?.focus()
    }
    document.addEventListener('keydown', shim)
    try {
      document.body.dispatchEvent(event)
    } finally {
      document.removeEventListener('keydown', shim)
    }
    return event
  }

  it('TC-2 reaches Да by Tab in the confirm popup over another popup and returns focus on close', async () => {
    const bottom = mount(PopupShell, {
      props: { visible: true },
      slots: {
        default: '<button class="tc2-trigger">Триггер</button><button class="tc2-other">Другое</button>',
      },
      attachTo: document.body,
    })
    await nextTick()
    const trigger = document.querySelector<HTMLElement>('.tc2-trigger')
    trigger?.focus()
    expect(document.activeElement).toBe(trigger)

    const wrapper = mountPopup()
    await nextTick()
    await nextTick()
    patchVisible()

    const noBtn = document.querySelector<HTMLElement>('.confirm-popup__btn')
    expect(document.activeElement).toBe(noBtn)

    const forward = pressTab(false)
    expect(forward.defaultPrevented).toBe(false)
    const [, yesBtn] = document.querySelectorAll<HTMLElement>('.confirm-popup__btn')
    expect(document.activeElement).toBe(yesBtn)

    await wrapper.setProps({ visible: false })
    await new Promise((resolve) => { setTimeout(resolve, 32) })
    expect(document.activeElement).toBe(trigger)

    const other = document.querySelector<HTMLElement>('.tc2-other')
    other?.focus()
    const backward = pressTab(true)
    expect(backward.defaultPrevented).toBe(false)
    expect(document.activeElement).toBe(document.querySelector('.tc2-trigger'))
    expect(document.querySelector('.tc2-trigger')?.closest('.popup-shell__overlay')).not.toBeNull()

    wrapper.unmount()
    bottom.unmount()
  })
})

describe('ConfirmPopup frame', () => {
  it('is 360 wide by the confirm-popup-max-width token', () => {
    expect(tokenValue('--confirm-popup-max-width')).toBe('360px')
    expect(styleBlock()).toContain('--confirm-popup-max-width')
    expect(styleBlock()).not.toMatch(/\b400px\b/)
  })

  it('takes its height from the content instead of a fixed value', () => {
    const root = topLevelDeclarations(ruleBody(/\.confirm-popup\s*\{/))

    expect(root).not.toMatch(/\bheight:/)
  })

  it('adds a 24 field over the card padding', () => {
    expect(styleBlock()).toMatch(/padding:\s*var\(--space-24\)/)
  })

  it('draws border-strong over the modal shadow', () => {
    const source = styleBlock()

    expect(source).toContain('var(--border-strong)')
    expect(source).toContain('var(--elevation-modal)')
  })

  it('fixes the Да width at 96 through a local variable', () => {
    const source = styleBlock()

    expect(source).toMatch(/--confirm-popup-action-width:\s*96px/)
    expect(source).toMatch(/width:\s*var\(--confirm-popup-action-width\)/)
  })

  it('leaves Нет at its content width', () => {
    const noButton = styleBlock().match(/&__btn\s*\{([^}]*)\}/)?.[1] ?? ''

    expect(noButton).toContain('flex: 0 0 auto')
    expect(noButton).not.toMatch(/\bwidth:/)
  })

  it('lays the actions out on its own instead of including and overriding popup-actions', () => {
    const source = styleBlock()
    const actions = source.match(/&__actions\s*\{([^}]*)\}/)?.[1] ?? ''
    const buttonRules = [...source.matchAll(/&__btn[^{]*\{([^}]*)\}/g)].map((match) => match[1] ?? '')
    const declarations = buttonRules.join('\n')

    expect(source).not.toContain('popup-actions')
    expect(actions).toMatch(/justify-content:\s*space-between/)
    expect(declarations).toMatch(/flex:\s*(?!1\b)[^;]+/)
    expect(declarations).toContain('height: var(--control-height)')
  })

  it('renders the message as body 14 in the secondary colour', () => {
    const message = styleBlock().match(/&__message\s*\{([^}]*)\}/)?.[1] ?? ''

    expect(message).toContain('font-size: var(--text-body-sm)')
    expect(message).toContain('color: var(--login-text-secondary)')
  })

  it('renders the title as heading 16 on 24', () => {
    const title = styleBlock().match(/&__title\s*\{([^}]*)\}/)?.[1] ?? ''

    expect(title).toContain('font-size: var(--text-heading-xs)')
    expect(title).toContain('line-height: var(--leading-heading-xs)')
  })

  it('has no scoped style block', () => {
    expect(styleBlock()).not.toContain('scoped')
  })
})
