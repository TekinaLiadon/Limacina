import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import StartupError from '../StartupError.vue'
import { vFocus } from '@/06-shared'

const normalize = (text: string): string => text.replace(/\s+/g, ' ').trim()

const leafByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper.findAll('*').find((item) =>
    item.element.children.length === 0
    && normalize(item.text()) === text
    && item.element.tagName !== 'SCRIPT'
    && item.element.tagName !== 'STYLE')

const buttonByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper.findAll('button').find((button) => normalize(button.text()) === text)

const headingByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper.findAll('h1, h2, h3, h4').find((heading) => normalize(heading.text()) === text)

const precedes = (first: Element, second: Element): boolean =>
  (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0

const mountError = (props: { message: string; showSetup?: boolean }): VueWrapper =>
  mount(StartupError, {
    attachTo: document.body,
    props,
    global: {
      directives: { focus: vFocus },
    },
  })

afterEach((): void => {
  document.body.innerHTML = ''
})

describe('StartupError', () => {
  it('TC-11: shows the startup error head, reason and retry, with setup only when the launcher is not configured', () => {
    const wrapper = mountError({ message: 'disk error' })

    expect(wrapper.find('.startup-error').exists()).toBe(true)
    const eyebrow = leafByText(wrapper, 'Ошибка запуска')
    const title = headingByText(wrapper, 'Не удалось загрузить данные лаунчера')
    const message = leafByText(wrapper, 'disk error')
    const retry = buttonByText(wrapper, 'Повторить')
    expect(eyebrow).toBeDefined()
    expect(title).toBeDefined()
    expect(message).toBeDefined()
    expect(retry).toBeDefined()
    expect(retry!.classes()).not.toContain('btn-primary')
    expect(retry!.classes()).not.toContain('startup-error__retry')
    expect(precedes(eyebrow!.element, title!.element)).toBe(true)
    expect(precedes(title!.element, message!.element)).toBe(true)
    expect(precedes(message!.element, retry!.element)).toBe(true)
    expect(buttonByText(wrapper, 'Настроить лаунчер')).toBeUndefined()

    wrapper.unmount()

    const configured = mountError({ message: 'disk error', showSetup: true })

    expect(buttonByText(configured, 'Повторить')).toBeDefined()
    expect(buttonByText(configured, 'Настроить лаунчер')).toBeDefined()
    configured.unmount()
  })

  it('TC-11: focuses the first action when the error screen appears', async () => {
    const wrapper = mountError({ message: 'disk error' })
    await nextTick()
    await flushPromises()

    const retry = buttonByText(wrapper, 'Повторить')
    expect(retry).toBeDefined()
    expect(document.activeElement).toBe(retry!.element)

    wrapper.unmount()
  })

  it('TC-12: retry calls the init retry and setup opens the first-run screen', async () => {
    const wrapper = mountError({ message: 'disk error', showSetup: true })

    await buttonByText(wrapper, 'Повторить')!.trigger('click')
    expect(wrapper.emitted('retry')).toHaveLength(1)
    expect(wrapper.emitted('setup')).toBeUndefined()

    await buttonByText(wrapper, 'Настроить лаунчер')!.trigger('click')
    expect(wrapper.emitted('setup')).toHaveLength(1)

    wrapper.unmount()
  })
})
