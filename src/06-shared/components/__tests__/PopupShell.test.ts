import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { defineComponent, h, type VNode } from 'vue'
import Dropdown from '../Dropdown.vue'
import PopupShell from '../PopupShell.vue'

const shellSource = readFileSync(
  join(process.cwd(), 'src/06-shared/components/PopupShell.vue'),
  'utf-8',
)

const flushFrames = (): Promise<void> =>
  new Promise((resolve) => {
    setTimeout(resolve, 32)
  })

const mountShell = (props: Record<string, unknown> = {}) =>
  mount(PopupShell, {
    props: { visible: true, ...props },
    slots: { default: '<button class="shell-slot-btn">Кнопка</button>' },
    attachTo: document.body,
  })

const overlay = (): HTMLElement | null =>
  document.body.querySelector<HTMLElement>('.popup-shell__overlay')

const panel = (): HTMLElement | null =>
  document.body.querySelector<HTMLElement>('.popup-shell__panel')

const pressEscape = (): void => {
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
}

describe('PopupShell', () => {
  it('renders nothing in body while hidden', () => {
    const wrapper = mountShell({ visible: false })

    expect(overlay()).toBeNull()
    wrapper.unmount()
  })

  it('renders a teleported dialog with aria-label and panel class', async () => {
    const wrapper = mountShell({ ariaLabel: 'Загрузка Java', panelClass: 'alt-java-popup' })
    await wrapper.vm.$nextTick()

    const dialog = panel()
    expect(dialog).not.toBeNull()
    expect(dialog?.getAttribute('role')).toBe('dialog')
    expect(dialog?.getAttribute('aria-modal')).toBe('true')
    expect(dialog?.getAttribute('aria-label')).toBe('Загрузка Java')
    expect(dialog?.classList.contains('popup-panel')).toBe(true)
    expect(dialog?.classList.contains('alt-java-popup')).toBe(true)
    wrapper.unmount()
  })

  it('puts the overlay class on the overlay element', async () => {
    const wrapper = mountShell({ overlayClass: 'custom-overlay' })
    await wrapper.vm.$nextTick()

    expect(overlay()?.classList.contains('custom-overlay')).toBe(true)
    wrapper.unmount()
  })

  it('names the dialog via the labelledby prop or an aria-labelledby attribute', async () => {
    const wrapper = mountShell({ ariaLabelledby: 'popup-message' })
    await wrapper.vm.$nextTick()

    expect(panel()?.getAttribute('aria-labelledby')).toBe('popup-message')
    wrapper.unmount()
  })

  it('emits close on Escape while visible', () => {
    const wrapper = mountShell()

    pressEscape()

    expect(wrapper.emitted('close')).toHaveLength(1)
    wrapper.unmount()
  })

  it('ignores Escape while hidden', () => {
    const wrapper = mountShell({ visible: false })

    pressEscape()

    expect(wrapper.emitted('close')).toBeUndefined()
    wrapper.unmount()
  })

  it('emits close on overlay click but not on panel click', async () => {
    const wrapper = mountShell()
    await wrapper.vm.$nextTick()

    overlay()?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    expect(wrapper.emitted('close')).toHaveLength(1)

    panel()?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    expect(wrapper.emitted('close')).toHaveLength(1)
    wrapper.unmount()
  })

  it('unmounts slot content when hidden in regular mode', async () => {
    const wrapper = mountShell()
    await wrapper.vm.$nextTick()

    expect(document.body.querySelector('.shell-slot-btn')).not.toBeNull()

    await wrapper.setProps({ visible: false })
    await flushFrames()

    expect(document.body.querySelector('.shell-slot-btn')).toBeNull()
    wrapper.unmount()
  })

  it('keeps the persistent shell mounted and hidden while not visible', async () => {
    const wrapper = mountShell({ persistent: true, visible: false })
    await wrapper.vm.$nextTick()

    expect(overlay()).not.toBeNull()
    expect(overlay()?.style.display).toBe('none')
    expect(document.body.querySelector('.shell-slot-btn')).not.toBeNull()
    wrapper.unmount()
  })

  it('keeps persistent slot content alive across visibility flips', async () => {
    const wrapper = mountShell({ persistent: true, visible: false })
    await wrapper.vm.$nextTick()

    await wrapper.setProps({ visible: true })
    await flushFrames()
    expect(overlay()?.style.display).not.toBe('none')
    expect(document.body.querySelector('.shell-slot-btn')).not.toBeNull()

    await wrapper.setProps({ visible: false })
    await flushFrames()
    expect(overlay()?.style.display).toBe('none')
    expect(document.body.querySelector('.shell-slot-btn')).not.toBeNull()
    wrapper.unmount()
  })

  it('reacts to Escape only while visible in persistent mode', async () => {
    const wrapper = mountShell({ persistent: true, visible: false })
    await wrapper.vm.$nextTick()

    pressEscape()
    expect(wrapper.emitted('close')).toBeUndefined()

    await wrapper.setProps({ visible: true })
    pressEscape()
    expect(wrapper.emitted('close')).toHaveLength(1)
    wrapper.unmount()
  })
})

describe('PopupShell title', () => {
  it('renders the title as the dialog heading and names the dialog by it', async () => {
    const wrapper = mountShell({ title: 'Загрузка Java' })
    await wrapper.vm.$nextTick()

    const heading = panel()?.querySelector('h2.popup-shell__title')
    expect(heading?.textContent).toBe('Загрузка Java')
    expect(panel()?.getAttribute('aria-labelledby')).toBe(heading?.id)
    expect(panel()?.getAttribute('aria-label')).toBeNull()
    wrapper.unmount()
  })

  it('keeps an explicit labelledby over the title', async () => {
    const wrapper = mountShell({ title: 'Загрузка Java', ariaLabelledby: 'popup-message' })
    await wrapper.vm.$nextTick()

    expect(panel()?.getAttribute('aria-labelledby')).toBe('popup-message')
    wrapper.unmount()
  })

  it('renders no heading without a title', async () => {
    const wrapper = mountShell({ ariaLabel: 'Загрузка Java' })
    await wrapper.vm.$nextTick()

    expect(panel()?.querySelector('.popup-shell__title')).toBeNull()
    expect(panel()?.getAttribute('aria-labelledby')).toBeNull()
    wrapper.unmount()
  })

  it('styles the heading with the shared popup-title mixin', () => {
    const style = shellSource.slice(shellSource.indexOf('<style'))

    expect(style).toContain('@include mixins.popup-title')
  })
})

describe('PopupShell frame', () => {
  it('draws the overlay with the popup-overlay mixin instead of raw declarations', () => {
    const style = shellSource.slice(shellSource.indexOf('<style'))

    expect(style).toContain('@include mixins.popup-overlay')
    expect(style).not.toMatch(/background:\s*#/)
    expect(style).not.toContain('scoped')
  })

  it('renders the default slot inside the dialog panel', async () => {
    const wrapper = mountShell()
    await wrapper.vm.$nextTick()

    expect(panel()?.querySelector('.shell-slot-btn')).not.toBeNull()
    wrapper.unmount()
  })
})

describe('PopupShell escape stack', () => {
  it('closes only the topmost dialog when two are visible', async () => {
    const bottom = mountShell()
    const top = mountShell()
    await top.vm.$nextTick()

    pressEscape()

    expect(top.emitted('close')).toHaveLength(1)
    expect(bottom.emitted('close')).toBeUndefined()

    top.unmount()
    bottom.unmount()
  })

  it('passes Escape to the dialog below after the top one hides', async () => {
    const bottom = mountShell()
    const top = mountShell()

    pressEscape()
    expect(top.emitted('close')).toHaveLength(1)
    expect(bottom.emitted('close')).toBeUndefined()

    await top.setProps({ visible: false })
    pressEscape()

    expect(bottom.emitted('close')).toHaveLength(1)

    top.unmount()
    bottom.unmount()
  })

  it('treats the most recently shown dialog as the top one', async () => {
    const early = mountShell({ visible: false })
    const late = mountShell({ visible: false })
    await early.setProps({ visible: true })
    await late.setProps({ visible: true })

    pressEscape()

    expect(late.emitted('close')).toHaveLength(1)
    expect(early.emitted('close')).toBeUndefined()

    early.unmount()
    late.unmount()
  })

  it('skips Escape already consumed by an inner widget', () => {
    const wrapper = mountShell()

    const consumed = new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })
    consumed.preventDefault()
    window.dispatchEvent(consumed)

    expect(wrapper.emitted('close')).toBeUndefined()
    wrapper.unmount()
  })
  it('closes only the dropdown list on Escape inside a popup', async () => {
    const Host = defineComponent({
      setup(): () => VNode {
        return (): VNode =>
          h(Dropdown, {
            options: [{ title: 'Вариант', value: 'one' }],
            modelValue: 'one',
          })
      },
    })
    const wrapper = mount(PopupShell, {
      props: { visible: true },
      slots: { default: Host },
      attachTo: document.body,
    })
    await wrapper.vm.$nextTick()

    document.body.querySelector<HTMLElement>('.select-base__value')?.click()
    await wrapper.vm.$nextTick()
    expect(document.body.querySelector('.select-base-options')).not.toBeNull()

    document.body.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    )
    await wrapper.vm.$nextTick()
    expect(document.body.querySelector('.select-base-options')).toBeNull()
    expect(wrapper.emitted('close')).toBeUndefined()

    document.body.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    )
    await wrapper.vm.$nextTick()
    expect(wrapper.emitted('close')).toHaveLength(1)

    wrapper.unmount()
  })
})

describe('PopupShell nested layers TC-2', () => {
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
      const focusables = [
        ...document.body.querySelectorAll<HTMLElement>('button:not([disabled])'),
      ]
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

  it('TC-2 keeps Tab in the upper popup while nested and holds the lower one after close', async () => {
    const bottom = mount(PopupShell, {
      props: { visible: true },
      slots: {
        default:
          '<button class="tc2-trigger">Триггер</button><button class="tc2-other">Другое</button>',
      },
      attachTo: document.body,
    })
    await bottom.vm.$nextTick()
    const trigger = document.querySelector<HTMLElement>('.tc2-trigger')
    trigger?.focus()
    expect(document.activeElement).toBe(trigger)

    const top = mount(PopupShell, {
      props: { visible: true },
      slots: { default: '<button class="tc2-top-first">Верх1</button><button class="tc2-top-last">Верх2</button>' },
      attachTo: document.body,
    })
    await top.vm.$nextTick()
    patchVisible()

    const topFirst = document.querySelector<HTMLElement>('.tc2-top-first')
    topFirst?.focus()
    const forward = pressTab(false)
    expect(forward.defaultPrevented).toBe(false)
    expect(document.activeElement).toBe(document.querySelector('.tc2-top-last'))

    const wrap = pressTab(false)
    expect(wrap.defaultPrevented).toBe(true)
    expect(document.activeElement).toBe(topFirst)

    await top.setProps({ visible: false })
    await flushFrames()
    expect(document.activeElement).toBe(trigger)

    const bottomOther = document.querySelector<HTMLElement>('.tc2-other')
    bottomOther?.focus()
    const bottomWrap = pressTab(false)
    expect(bottomWrap.defaultPrevented).toBe(true)
    expect(document.activeElement).toBe(document.querySelector('.tc2-trigger'))

    top.unmount()
    bottom.unmount()
  })
})
