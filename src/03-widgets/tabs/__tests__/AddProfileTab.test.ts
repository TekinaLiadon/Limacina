import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import AddProfileTab from '../AddProfileTab.vue'
import {
  clearSession,
  createOfflineProfile,
  createServerProfile,
  getLoaderVersions,
  getMinecraftVersions,
} from '@/06-shared/api'
import { useNotificationStore } from '@/05-entities'
import { makeProjectConfig } from '@/test-support/fixtures'

const push = vi.hoisted(() => vi.fn())

vi.mock('vue-router', () => ({
  useRouter: (): { push: typeof push } => ({ push }),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  clearSession: vi.fn(),
  createOfflineProfile: vi.fn(),
  createServerProfile: vi.fn(),
  getLoaderVersions: vi.fn(),
  getMinecraftVersions: vi.fn(),
}))

interface StyleRule {
  selector: string
  declarations: Map<string, string>
}

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenMap = new Map<string, string>()
for (const match of colorsSource.matchAll(/(--[\w-]+):\s*([^;]+);/g)) {
  const [, name, value] = match
  if (name !== undefined && value !== undefined) tokenMap.set(name, value.trim())
}

const resolveVars = (value: string): string => {
  let result = value
  for (let pass = 0; pass < 4; pass += 1) {
    const next = result.replace(/var\((--[\w-]+)\)/g, (token, name: string) => tokenMap.get(name) ?? token)
    if (next === result) break
    result = next
  }
  return result
}

const normalize = (text: string): string => text.replace(/\s+/g, ' ').trim()

const parseDeclarations = (body: string): Map<string, string> => {
  const declarations = new Map<string, string>()
  for (const part of body.split(';')) {
    const separator = part.indexOf(':')
    if (separator < 0) continue
    const property = part.slice(0, separator).trim()
    const value = part.slice(separator + 1).trim()
    if (property !== '' && value !== '') declarations.set(property, value)
  }
  return declarations
}

const parseRules = (css: string): StyleRule[] => {
  const rules: StyleRule[] = []
  let index = 0
  const skipWhitespace = (): void => {
    while (index < css.length && /\s/.test(css[index] ?? '')) index += 1
  }
  const readUntil = (chars: string): string => {
    const start = index
    while (index < css.length && !chars.includes(css[index] ?? '')) index += 1
    return css.slice(start, index)
  }
  const skipBlock = (): void => {
    let depth = 1
    while (index < css.length && depth > 0) {
      const char = css[index]
      if (char === '{') depth += 1
      else if (char === '}') depth -= 1
      index += 1
    }
  }
  const parse = (stopAtClosingBrace: boolean): void => {
    while (index < css.length) {
      skipWhitespace()
      if (index >= css.length) break
      if (css[index] === '}') {
        index += 1
        if (stopAtClosingBrace) return
        continue
      }
      const head = readUntil('{}').trim()
      if (css[index] !== '{') {
        if (css[index] === '}') {
          index += 1
          if (stopAtClosingBrace) return
        }
        continue
      }
      index += 1
      if (head.startsWith('@')) {
        if (head.startsWith('@keyframes') || head.startsWith('@font-face')) skipBlock()
        else parse(true)
        continue
      }
      const bodyStart = index
      let depth = 0
      while (index < css.length) {
        const char = css[index]
        if (char === '{') depth += 1
        else if (char === '}') {
          if (depth === 0) break
          depth -= 1
        }
        index += 1
      }
      const body = css.slice(bodyStart, index)
      if (css[index] === '}') index += 1
      rules.push({ selector: head, declarations: parseDeclarations(body) })
    }
  }
  parse(false)
  return rules
}

const compileRules = (relativePath: string): StyleRule[] => {
  const source = readFileSync(join(process.cwd(), relativePath), 'utf-8')
  const styleStart = source.indexOf('<style')
  const styleEnd = source.indexOf('</style>')
  if (styleStart < 0 || styleEnd < 0) return []
  const openEnd = source.indexOf('>', styleStart)
  const scss = source.slice(openEnd + 1, styleEnd).replace(/@\//g, 'src/')
  const { css } = compileString(scss, { loadPaths: [process.cwd()] })
  return parseRules(css)
}

const matchesElement = (element: Element, selector: string): boolean => {
  try {
    return element.matches(selector)
  } catch {
    return false
  }
}

const directStyle = (element: Element, rules: StyleRule[]): Map<string, string> => {
  const result = new Map<string, string>()
  for (const rule of rules) {
    if (rule.selector.includes(':') || rule.selector.startsWith('@')) continue
    if (!matchesElement(element, rule.selector)) continue
    for (const [property, value] of rule.declarations) result.set(property, value)
  }
  return result
}

const styleFor = (element: Element, rules: StyleRule[]): Map<string, string> => {
  const chain: Element[] = []
  let current: Element | null = element
  while (current !== null && current.tagName !== 'BODY') {
    chain.unshift(current)
    current = current.parentElement
  }
  const result = new Map<string, string>()
  for (const node of chain) {
    for (const [property, value] of directStyle(node, rules)) result.set(property, value)
  }
  return result
}

const pageRules = [
  ...compileRules('src/03-widgets/tabs/AddProfileTab.vue'),
  ...compileRules('src/03-widgets/tabs/profile/ProfileFormShell.vue'),
  ...compileRules('src/06-shared/components/SegmentedControl.vue'),
]

const titleLeaf = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const match = wrapper
    .findAll('*')
    .find((item) =>
      item.element.children.length === 0
      && normalize(item.text()) === text
      && item.element.tagName !== 'BUTTON'
      && item.element.closest('[role="tablist"]') === null)
  if (!match) throw new Error(`Заголовок «${text}» не найден`)
  return match
}

const inputByLabel = (wrapper: VueWrapper, labelText: string): DOMWrapper<HTMLInputElement> => {
  const label = wrapper.findAll('label').find((item) => normalize(item.text()) === labelText)
  if (!label) throw new Error(`Подпись поля «${labelText}» не найдена`)
  const id = label.attributes('for')
  if (!id) throw new Error(`Подпись «${labelText}» не связана с полем через for`)
  const input = wrapper.findAll<HTMLInputElement>('input').find((item) => item.attributes('id') === id)
  if (!input) throw new Error(`Поле для подписи «${labelText}» не найдено`)
  return input
}

const expectTitleRole = (element: Element, rules: StyleRule[]): void => {
  const styles = styleFor(element, rules)
  const fontSize = styles.get('font-size') ?? ''
  const lineHeight = styles.get('line-height') ?? ''
  const fontFamily = styles.get('font-family') ?? ''
  expect(fontSize === 'var(--text-title)' || resolveVars(fontSize).trim() === '20px').toBe(true)
  expect(lineHeight === 'var(--leading-title)' || resolveVars(lineHeight).trim() === '28px').toBe(true)
  expect(fontFamily.includes('var(--font-display)') || resolveVars(fontFamily).includes('Onest')).toBe(true)
}

const expectPagePadding = (root: Element, rules: StyleRule[]): void => {
  const styles = directStyle(root, rules)
  const padding = styles.get('padding') ?? ''
  const top = styles.get('padding-top') ?? ''
  const left = styles.get('padding-left') ?? ''
  const vertical = padding.includes('--page-padding-y') || resolveVars(top || padding).trim() === '28px'
  const horizontal = padding.includes('--page-padding-x') || resolveVars(left || padding).trim() === '28px'
  expect(vertical).toBe(true)
  expect(horizontal).toBe(true)
}

const hasWidthCap = (elements: Element[], rules: StyleRule[], limit: number): boolean =>
  elements.some((element) => {
    const styles = directStyle(element, rules)
    return ['width', 'max-width'].some((property) => {
      const value = styles.get(property) ?? ''
      return value.includes(String(limit)) || resolveVars(value).includes(String(limit))
    })
  })

const mountTab = (embedded: boolean) =>
  mount(AddProfileTab, {
    props: { embedded },
    global: {
      stubs: {
        ServerProfileForm: true,
        OfflineProfileForm: true,
      },
    },
  })

const mountPage = (embedded = false) =>
  mount(AddProfileTab, {
    props: { embedded },
  })

describe('AddProfileTab', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    push.mockReset()
    vi.mocked(clearSession).mockReset().mockResolvedValue(undefined)
    vi.mocked(createOfflineProfile).mockReset()
    vi.mocked(createServerProfile).mockReset()
    vi.mocked(getLoaderVersions).mockReset().mockResolvedValue([])
    vi.mocked(getMinecraftVersions).mockReset().mockResolvedValue(['1.20.1'])
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('renders its own title and no step eyebrow on the standalone route', () => {
    const wrapper = mountTab(false)

    expect(wrapper.get('h2').text()).toBe('Добавить профиль')
    expect(wrapper.find('.add-profile-tab__eyebrow').exists()).toBe(false)
    expect(wrapper.classes()).not.toContain('add-profile-tab--embedded')

    wrapper.unmount()
  })

  it('carries the first-run step head when embedded in the setup wizard', () => {
    const wrapper = mountTab(true)

    expect(wrapper.get('.add-profile-tab__eyebrow').text()).toBe('Первый запуск')
    expect(wrapper.get('h1').text()).toBe('Добавить профиль')
    expect(wrapper.find('h2').exists()).toBe(false)
    expect(wrapper.classes()).toContain('add-profile-tab--embedded')

    wrapper.unmount()
  })

  it('TC-1: opens with the page title, server and offline segment and the form card within the sheet field', () => {
    const wrapper = mountPage()
    const root = wrapper.get('.add-profile-tab')
    const card = wrapper.get('[role="group"]')
    const title = titleLeaf(wrapper, 'Добавить профиль')
    const tablist = wrapper.get('[role="tablist"]')

    expect(root.element.contains(title.element)).toBe(true)
    expect(card.element.contains(title.element)).toBe(false)
    expectTitleRole(title.element, pageRules)
    expect(tablist.findAll('[role="tab"]').map((tab) => normalize(tab.text()))).toEqual(['Сервер', 'Одиночная игра'])
    expect(root.element.contains(tablist.element)).toBe(true)
    expect(card.element.contains(tablist.element)).toBe(false)
    expect(root.element.contains(card.element)).toBe(true)
    expectPagePadding(root.element, pageRules)
    expect(title.element.compareDocumentPosition(tablist.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(tablist.element.compareDocumentPosition(card.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(hasWidthCap([card.element, ...Array.from(card.element.querySelectorAll('form'))], pageRules, 520)).toBe(true)

    wrapper.unmount()
  })

  it('TC-4: switches the profile kind with the segment, marks the active tab and clears errors without dropping the other form', async () => {
    vi.mocked(createServerProfile).mockRejectedValueOnce(new Error('unreachable server'))
    const wrapper = mountPage()
    const tabs = (): DOMWrapper<Element>[] => wrapper.findAll('[role="tab"]')

    expect(tabs().map((tab) => normalize(tab.text()))).toEqual(['Сервер', 'Одиночная игра'])
    expect(tabs()[0]?.attributes('aria-selected')).toBe('true')
    expect(tabs()[0]?.attributes('tabindex')).toBe('0')
    expect(tabs()[1]?.attributes('aria-selected')).toBe('false')
    expect(tabs()[1]?.attributes('tabindex')).toBe('-1')
    expect(tabs()[0]?.attributes('id')).toBe('add-profile-kind-server')
    expect(tabs()[0]?.attributes('aria-controls')).toBe('add-profile-kind-panel')
    expect(wrapper.get('[role="tabpanel"]').attributes('aria-labelledby')).toBe('add-profile-kind-server')
    const activeStyle = directStyle(tabs()[0]!.element, pageRules)
    expect(activeStyle.get('background') ?? activeStyle.get('background-color')).toBe('var(--surface-active)')

    await inputByLabel(wrapper, 'Адрес сервера').setValue('mc.example.com')
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(wrapper.text()).toContain('unreachable server')

    await tabs()[1]!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('unreachable server')
    expect(tabs()[1]?.attributes('aria-selected')).toBe('true')
    expect(tabs()[0]?.attributes('aria-selected')).toBe('false')
    expect(titleLeaf(wrapper, 'Одиночная игра')).toBeDefined()

    await inputByLabel(wrapper, 'Название профиля').setValue('My profile')
    await tabs()[0]!.trigger('click')
    await flushPromises()
    expect(inputByLabel(wrapper, 'Адрес сервера').element.value).toBe('mc.example.com')
    await tabs()[1]!.trigger('click')
    await flushPromises()
    expect(inputByLabel(wrapper, 'Название профиля').element.value).toBe('My profile')

    wrapper.unmount()
  })

  it('TC-12: adds a server profile, navigates home, clears the url and notifies', async () => {
    vi.mocked(createServerProfile).mockResolvedValue(makeProjectConfig({ projectName: 'example', online: true }))
    const wrapper = mountPage()

    await inputByLabel(wrapper, 'Адрес сервера').setValue('mc.example.com')
    await wrapper.get('form').trigger('submit')
    await flushPromises()

    expect(createServerProfile).toHaveBeenCalledWith('mc.example.com')
    expect(push).toHaveBeenCalledWith({ name: 'Accounts' })
    expect(inputByLabel(wrapper, 'Адрес сервера').element.value).toBe('')
    expect(useNotificationStore().message).toBe('Сервер "example" добавлен')

    wrapper.unmount()
  })

  it('TC-13: creates an offline profile, navigates home, clears the name and notifies', async () => {
    vi.mocked(createOfflineProfile).mockResolvedValue(makeProjectConfig({ projectName: 'My profile', online: false }))
    const wrapper = mountPage()

    await wrapper.findAll('[role="tab"]')[1]!.trigger('click')
    await flushPromises()
    await inputByLabel(wrapper, 'Название профиля').setValue('My profile')
    await wrapper.get('form').trigger('submit')
    await flushPromises()

    expect(createOfflineProfile).toHaveBeenCalledWith('My profile', '1.20.1', 'vanilla', null)
    expect(push).toHaveBeenCalledWith({ name: 'Accounts' })
    expect(inputByLabel(wrapper, 'Название профиля').element.value).toBe('')
    expect(useNotificationStore().message).toBe('Профиль "My profile" создан')

    wrapper.unmount()
  })

  it('TC-17: keeps the first-run label and page title in embedded mode, switches kinds and hides Back', async () => {
    const wrapper = mountPage(true)
    const eyebrow = wrapper.get('.add-profile-tab__eyebrow')
    const title = titleLeaf(wrapper, 'Добавить профиль')

    expect(normalize(eyebrow.text())).toBe('Первый запуск')
    expect(normalize(title.text())).toBe('Добавить профиль')
    expectTitleRole(title.element, pageRules)
    expect(eyebrow.element.compareDocumentPosition(title.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    await wrapper.findAll('[role="tab"]')[1]!.trigger('click')
    await flushPromises()
    expect(titleLeaf(wrapper, 'Одиночная игра')).toBeDefined()
    expect(wrapper.findAll('button').some((button) => normalize(button.text()) === 'Назад')).toBe(false)

    wrapper.unmount()
  })
})
