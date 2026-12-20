import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { h, nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import AuthForm from '../AuthForm.vue'
import AuthTabsWidget from '@/03-widgets/tabs/accounts/AuthTabsWidget.vue'
import ProjectBanner from '@/03-widgets/tabs/accounts/ProjectBanner.vue'
import {
  AUTH_LOGIN_TAB,
  MIN_LOGIN_LENGTH,
  MIN_PASSWORD_LENGTH,
  minLengthMessage,
  useAccountsStore,
  useCoreStore,
} from '@/05-entities'
import { authLogin, authRegister, authLogins, getSessionInfo } from '@/06-shared/api'
import { useAccountsPage } from '@/04-features'
import { makeProjectConfig } from '@/test-support/fixtures'
import { withSetup } from '@/test-support/withSetup'
import { setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogin: vi.fn(),
  authRegister: vi.fn(),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  getSessionInfo: vi.fn(),
}))

interface StyleRule {
  selector: string
  declarations: string
}

interface CompiledComponent {
  css: string
  rules: StyleRule[]
}

interface TextFieldPair {
  label: DOMWrapper<Element>
  input: DOMWrapper<HTMLInputElement>
}

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const normalize = (text: string): string => text.replace(/\s+/g, ' ').trim()

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match?.[1]) throw new Error(`Токен ${name} не найден в colors.scss`)
  return match[1].trim()
}

const ownDeclarations = (body: string): string => {
  let declarations = ''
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
    if (depth === 0) declarations += char
  }
  return declarations
}

const collectRules = (source: string): StyleRule[] => {
  const rules: StyleRule[] = []
  const stack: { resolved: string; bodyStart: number }[] = []
  let headStart = 0
  for (let index = 0; index < source.length; index += 1) {
    const char = source[index]
    if (char === '{') {
      const raw = source.slice(headStart, index)
      const head = raw.slice(raw.lastIndexOf(';') + 1).trim()
      const parent = stack[stack.length - 1]?.resolved ?? ''
      const resolved = head.includes('&') ? head.replace(/&/g, parent) : parent === '' ? head : `${parent} ${head}`
      stack.push({ resolved, bodyStart: index + 1 })
      headStart = index + 1
    } else if (char === '}') {
      const entry = stack.pop()
      if (entry) {
        rules.push({ selector: entry.resolved, declarations: ownDeclarations(source.slice(entry.bodyStart, index)) })
      }
      headStart = index + 1
    }
  }
  return rules
}

const compileComponent = (relativePath: string): CompiledComponent => {
  const source = readFileSync(join(process.cwd(), relativePath), 'utf-8')
  const styleStart = source.indexOf('<style')
  const styleEnd = source.indexOf('</style>')
  if (styleStart < 0 || styleEnd < 0) return { css: '', rules: [] }
  const style = source.slice(styleStart, styleEnd)
  const scss = style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/')
  const { css } = compileString(scss, { loadPaths: [process.cwd()] })
  return { css, rules: collectRules(css) }
}

const bannerStyle = compileComponent('src/03-widgets/tabs/accounts/ProjectBanner.vue')
const tabsStyle = compileComponent('src/03-widgets/tabs/accounts/AuthTabsWidget.vue')
const segmentedStyle = compileComponent('src/06-shared/components/SegmentedControl.vue')
const tabsPaintRules = [...tabsStyle.rules, ...segmentedStyle.rules]
const formStyle = compileComponent('src/03-widgets/tabs/login/AuthForm.vue')
const inputStyle = compileComponent('src/06-shared/components/Input.vue')
const buttonStyle = compileComponent('src/06-shared/components/Button.vue')

const layoutRules = [...bannerStyle.rules, ...tabsStyle.rules, ...formStyle.rules]
const controlRules = [...formStyle.rules, ...tabsStyle.rules, ...inputStyle.rules, ...buttonStyle.rules]

const parseDeclarations = (source: string): Map<string, string> => {
  const declarations = new Map<string, string>()
  for (const part of source.split(';')) {
    const separator = part.indexOf(':')
    if (separator < 0) continue
    const property = part.slice(0, separator).trim()
    const value = part.slice(separator + 1).trim()
    if (property !== '' && value !== '') declarations.set(property, value)
  }
  return declarations
}

const safeMatches = (element: Element, selector: string): boolean => {
  try {
    return element.matches(selector)
  } catch {
    return false
  }
}

const matchingRules = (element: Element, rules: StyleRule[]): StyleRule[] =>
  rules.filter((rule) => {
    if (rule.selector.includes(':') || rule.selector.includes('@')) return false
    return safeMatches(element, rule.selector)
  })

const declarationsFor = (element: Element, rules: StyleRule[]): Map<string, string> => {
  const merged = new Map<string, string>()
  for (const rule of matchingRules(element, rules)) {
    for (const [property, value] of parseDeclarations(rule.declarations)) {
      merged.set(property, value)
    }
  }
  return merged
}

const inheritedProperty = (element: Element, property: string, rules: StyleRule[]): string | undefined => {
  let current: Element | null = element
  while (current !== null) {
    const value = declarationsFor(current, rules).get(property)
    if (value !== undefined) return value
    current = current.parentElement
  }
  return undefined
}

const substituteTokens = (value: string): string =>
  value.replace(/var\((--[\w-]+)\)/g, (_, name: string) => tokenValue(name))

const resolveLength = (value: string | undefined): number | null => {
  if (value === undefined) return null
  const substituted = substituteTokens(value).trim()
  if (/^-?\d+(?:\.\d+)?px$/.test(substituted)) return Number.parseFloat(substituted)
  const { css } = compileString(`.probe { width: ${substituted}; }`)
  const match = css.match(/width:\s*(-?\d+(?:\.\d+)?)(px)?/)
  if (!match?.[1]) return null
  return Number(match[1])
}

const splitCssValues = (value: string): string[] => {
  const parts: string[] = []
  let depth = 0
  let current = ''
  for (const char of value) {
    if (char === '(') depth += 1
    if (char === ')') depth -= 1
    if (/\s/.test(char) && depth === 0) {
      if (current !== '') parts.push(current)
      current = ''
      continue
    }
    current += char
  }
  if (current !== '') parts.push(current)
  return parts
}

type BoxSide = 'top' | 'right' | 'bottom' | 'left'

const boxSideValue = (declarations: Map<string, string>, property: string, side: BoxSide): string | undefined => {
  const direct = declarations.get(`${property}-${side}`)
  if (direct !== undefined) return direct
  if (side === 'top' || side === 'bottom') {
    const blockSide = declarations.get(`${property}-block-${side === 'top' ? 'start' : 'end'}`)
    if (blockSide !== undefined) return blockSide
    const block = declarations.get(`${property}-block`)
    if (block !== undefined) return block
  }
  if (side === 'left' || side === 'right') {
    const inlineSide = declarations.get(`${property}-inline-${side === 'left' ? 'start' : 'end'}`)
    if (inlineSide !== undefined) return inlineSide
    const inline = declarations.get(`${property}-inline`)
    if (inline !== undefined) return inline
  }
  const shorthand = declarations.get(property)
  if (shorthand === undefined) return undefined
  const parts = splitCssValues(shorthand)
  if (parts.length === 0) return undefined
  if (parts.length === 1) return parts[0]
  if (parts.length === 2) return side === 'top' || side === 'bottom' ? parts[0] : parts[1]
  if (parts.length === 3) {
    if (side === 'top') return parts[0]
    if (side === 'bottom') return parts[2]
    return parts[1]
  }
  if (side === 'top') return parts[0]
  if (side === 'right') return parts[1]
  if (side === 'bottom') return parts[2]
  return parts[3]
}

const boxSideLength = (declarations: Map<string, string>, property: string, side: BoxSide): number =>
  resolveLength(boxSideValue(declarations, property, side)) ?? 0

const rowGapOf = (declarations: Map<string, string>): number => {
  const rowGap = declarations.get('row-gap')
  if (rowGap !== undefined) return resolveLength(rowGap) ?? 0
  const gap = declarations.get('gap')
  if (gap === undefined) return 0
  const parts = splitCssValues(gap)
  return resolveLength(parts[0]) ?? 0
}

const isFlexOrGrid = (declarations: Map<string, string>): boolean => {
  const display = declarations.get('display') ?? ''
  return display.includes('flex') || display.includes('grid')
}

const resolvedLineHeight = (element: Element, rules: StyleRule[]): number => {
  const fontSize = resolveLength(inheritedProperty(element, 'font-size', rules)) ?? 16
  const lineHeight = inheritedProperty(element, 'line-height', rules)
  if (lineHeight === undefined) return fontSize * 1.2
  const substituted = substituteTokens(lineHeight).trim()
  if (/^\d*\.?\d+$/.test(substituted)) return fontSize * Number(substituted)
  return resolveLength(lineHeight) ?? fontSize * 1.2
}

const marginOf = (element: Element, side: BoxSide, rules: StyleRule[]): number =>
  boxSideLength(declarationsFor(element, rules), 'margin', side)

const elementHeight = (element: Element, rules: StyleRule[], depth = 0): number => {
  const declarations = declarationsFor(element, rules)
  if (declarations.get('display') === 'none') return 0
  const fixed = resolveLength(declarations.get('height'))
  if (fixed !== null) return fixed
  const minHeight = resolveLength(declarations.get('min-height')) ?? 0
  const paddingTop = boxSideLength(declarations, 'padding', 'top')
  const paddingBottom = boxSideLength(declarations, 'padding', 'bottom')
  const children = Array.from(element.children)
  if (children.length === 0) {
    const lines = Math.max(1, (element.textContent ?? '').split('\n').length)
    return Math.max(resolvedLineHeight(element, rules) * lines + paddingTop + paddingBottom, minHeight)
  }
  if (depth > 12) return minHeight
  const flex = isFlexOrGrid(declarations)
  const gap = flex ? rowGapOf(declarations) : 0
  let total = paddingTop + paddingBottom
  children.forEach((child, index) => {
    if (index > 0) total += gap
    total += outerHeight(child, rules, depth + 1)
  })
  return Math.max(total, minHeight)
}

const outerHeight = (element: Element, rules: StyleRule[], depth: number): number =>
  marginOf(element, 'top', rules) + elementHeight(element, rules, depth) + marginOf(element, 'bottom', rules)

const offsetTopWithin = (container: Element, target: Element, rules: StyleRule[]): number => {
  const declarations = declarationsFor(container, rules)
  const flex = isFlexOrGrid(declarations)
  const gap = flex ? rowGapOf(declarations) : 0
  let offset = boxSideLength(declarations, 'padding', 'top')
  for (const child of Array.from(container.children)) {
    if (child === target) return offset + marginOf(child, 'top', rules)
    if (child.contains(target)) {
      return offset + marginOf(child, 'top', rules) + offsetTopWithin(child, target, rules)
    }
    offset += marginOf(child, 'top', rules) + elementHeight(child, rules) + marginOf(child, 'bottom', rules)
    if (flex) offset += gap
  }
  throw new Error('Целевой элемент не найден внутри контейнера')
}

const hasHeight = (element: Element, expected: number): boolean =>
  matchingRules(element, controlRules).some((rule) => {
    const declarations = parseDeclarations(rule.declarations)
    return ['height', 'min-height'].some((property) => resolveLength(declarations.get(property)) === expected)
  })

const propertyValues = (element: Element, property: string, rules: StyleRule[]): string[] =>
  matchingRules(element, rules)
    .map((rule) => parseDeclarations(rule.declarations).get(property))
    .filter((value): value is string => value !== undefined)

const widthLimitOf = (value: string): number | null => {
  const resolved = resolveLength(value)
  if (resolved === 340) return 340
  if (value.replace(/\s+/g, '').includes('340px')) return 340
  return resolved
}

const hasWidthLimit340 = (element: Element, rules: StyleRule[]): boolean =>
  ['max-width', 'width'].some((property) =>
    propertyValues(element, property, rules).some((value) => widthLimitOf(value) === 340))

const findWidthLimiter = (input: Element, rules: StyleRule[]): Element | null => {
  let current: Element | null = input
  while (current !== null && current !== document.documentElement) {
    if (current.classList.contains('project-banner__content')) return null
    if (hasWidthLimit340(current, rules)) return current
    current = current.parentElement
  }
  return null
}

const hasFullWidth = (element: Element, rules: StyleRule[]): boolean =>
  element.classList.contains('btn-block') ||
  propertyValues(element, 'width', rules).some((value) => value.replace(/\s+/g, '').includes('100%'))

const bannerProps = (width: number): InstanceType<typeof ProjectBanner>['$props'] => ({
  projectName: 'Cordelia',
  versionLine: 'Minecraft 1.21.4 с Fabric',
  serverOffline: false,
  accountName: 'alice',
  sessionUsernames: [],
  nodes: [],
  width,
})

const prepareProject = (online = true, logins: string[] = []): void => {
  setActivePinia(createPinia())
  const core = useCoreStore()
  setProjectScope(core, 'proj', ['proj'])
  core.setProjectConfig(makeProjectConfig({ projectName: 'proj', online }))
  useAccountsStore().setLogins('proj', [...logins])
}

const mountFrame = (options: { width?: number; showBack?: boolean; online?: boolean; logins?: string[] } = {}) => {
  const { width = 1000, showBack = true, online = true, logins = [] } = options
  prepareProject(online, logins)
  return mount(ProjectBanner, {
    props: bannerProps(width),
    slots: {
      auth: () => h(AuthTabsWidget, { activeTab: AUTH_LOGIN_TAB, showBack }),
    },
    global: {
      stubs: {
        BannerCharacter: true,
      },
    },
  })
}

const authFormProps = (overrides: Partial<InstanceType<typeof AuthForm>['$props']> = {}) => ({
  username: '',
  password: '',
  submitLabel: 'Войти',
  isLoading: false,
  isDisabled: false,
  isBack: false,
  hidePassword: false,
  errorMessage: '',
  usernamePlaceholder: '',
  passwordPlaceholder: '',
  usernameList: [],
  usernameHint: '',
  passwordHint: '',
  ...overrides,
})

const findButton = (wrapper: VueWrapper, text: string): DOMWrapper<HTMLButtonElement> => {
  const button = wrapper
    .findAll<HTMLButtonElement>('button')
    .find((item) => normalize(item.text()) === text)
  if (!button) throw new Error(`Кнопка «${text}» не найдена`)
  return button
}

const hasButton = (wrapper: VueWrapper, text: string): boolean =>
  wrapper.findAll('button').some((item) => normalize(item.text()) === text)

const textLeaf = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper
    .findAll('*')
    .find((element) => element.element.children.length === 0 && normalize(element.text()).includes(text))

const requireTextLeaf = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const element = textLeaf(wrapper, text)
  if (!element) throw new Error(`Текст «${text}» не найден`)
  return element
}

const titleElement = (wrapper: VueWrapper): DOMWrapper<Element> => {
  const title = wrapper
    .findAll('*')
    .find((element) =>
      element.element.children.length === 0
      && normalize(element.text()) === 'Вход'
      && element.element.closest('[role="tablist"]') === null
      && element.element.tagName !== 'BUTTON')
  if (!title) throw new Error('Заголовок «Вход» не найден')
  return title
}

const labelAndInput = (wrapper: VueWrapper, labelText: string): TextFieldPair => {
  const label = wrapper.findAll('label').find((item) => normalize(item.text()) === labelText)
  if (!label) throw new Error(`Подпись поля «${labelText}» не найдена`)
  const id = label.attributes('for')
  if (!id) throw new Error(`Подпись «${labelText}» не связана с полем через for`)
  const input = wrapper.findAll<HTMLInputElement>('input').find((item) => item.attributes('id') === id)
  if (!input) throw new Error(`Поле для подписи «${labelText}» не найдено`)
  return { label, input }
}

const textInputs = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement>[] =>
  wrapper.findAll<HTMLInputElement>('input').filter((input) => input.attributes('type') !== 'checkbox')

const usernameInput = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> => {
  const input = textInputs(wrapper).find((item) => item.attributes('type') !== 'password')
  if (!input) throw new Error('Поле логина не найдено')
  return input
}

const passwordInput = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> => {
  const [input] = wrapper.findAll<HTMLInputElement>('input[type="password"]')
  if (!input) throw new Error('Поле пароля не найдено')
  return input
}

const horizontalPadding = (element: Element, rules: StyleRule[]): number => {
  const declarations = declarationsFor(element, rules)
  return boxSideLength(declarations, 'padding', 'left') + boxSideLength(declarations, 'padding', 'right')
}

describe('AuthForm', () => {
  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(authLogin).mockReset().mockResolvedValue(undefined)
    vi.mocked(authRegister).mockReset().mockResolvedValue(undefined)
    vi.mocked(authLogins).mockReset().mockResolvedValue([])
    vi.mocked(getSessionInfo).mockReset().mockResolvedValue(null)
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('TC-1: shows the login frame in the auth slot with the title, subtitle, tabs, labelled fields, checkbox and 48/40 buttons', () => {
    const wrapper = mountFrame()
    const card = wrapper.get('.project-banner__card')

    expect(tokenValue('--home-banner-height-auth')).toBe('484px')
    expect(card.classes()).toContain('project-banner__card--auth')
    const cardHeights = propertyValues(card.element, 'height', bannerStyle.rules)
    expect(resolveLength(cardHeights[cardHeights.length - 1])).toBe(484)

    const title = titleElement(wrapper)
    expect(normalize(title.text())).toBe('Вход')
    expect(inheritedProperty(title.element, 'font-family', layoutRules)).toBe('var(--font-display)')
    expect(inheritedProperty(title.element, 'font-size', layoutRules)).toBe('var(--text-title)')
    expect(inheritedProperty(title.element, 'line-height', layoutRules)).toBe('var(--leading-title)')

    const subtitle = requireTextLeaf(wrapper, 'Войдите в аккаунт, чтобы играть на сервере')
    expect(normalize(subtitle.text())).toBe('Войдите в аккаунт, чтобы играть на сервере')
    expect(inheritedProperty(subtitle.element, 'font-size', layoutRules)).toBe('var(--text-body-sm)')
    expect(inheritedProperty(subtitle.element, 'color', layoutRules)).toBe('var(--login-text-muted)')

    const tablist = wrapper.get('[role="tablist"]')
    const tabs = tablist.findAll('[role="tab"]')
    expect(tabs.map((tab) => normalize(tab.text()))).toEqual(['Вход', 'Регистрация'])
    const tablistDeclarations = declarationsFor(tablist.element, tabsPaintRules)
    expect(tablistDeclarations.get('background') ?? tablistDeclarations.get('background-color')).toBe('var(--surface-light)')
    const activeTab = tabs.find((tab) => tab.attributes('aria-selected') === 'true')
    expect(activeTab).toBeDefined()
    const activeTabDeclarations = declarationsFor(activeTab!.element, tabsPaintRules)
    expect(activeTabDeclarations.get('background') ?? activeTabDeclarations.get('background-color')).toBe('var(--surface-active)')

    const usernameField = labelAndInput(wrapper, 'Никнейм')
    expect(usernameField.label.element.compareDocumentPosition(usernameField.input.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    const passwordField = labelAndInput(wrapper, 'Пароль')
    expect(passwordField.label.element.compareDocumentPosition(passwordField.input.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(passwordField.input.attributes('type')).toBe('password')

    const checkbox = wrapper.find('input[type="checkbox"]')
    expect(checkbox.exists()).toBe(true)
    const checkboxLabel = wrapper.findAll('label').find((item) => normalize(item.text()).includes('Сохранить данные'))
    expect(checkboxLabel).toBeDefined()

    const submit = findButton(wrapper, 'Войти')
    expect(submit.classes()).toContain('btn-primary')
    expect(submit.attributes('type')).toBe('submit')
    expect(hasHeight(submit.element, 48)).toBe(true)

    const back = findButton(wrapper, 'Назад к аккаунтам')
    expect(back.classes()).toContain('btn-quiet')
    expect(hasHeight(back.element, 40)).toBe(true)

    wrapper.unmount()
  })

  it('TC-2: caps the fields and submit button to 340 inside the banner content and places the segment at 104 from the banner top', () => {
    const wrapper = mountFrame({ width: 1000 })
    const username = usernameInput(wrapper)
    const submit = findButton(wrapper, 'Войти')
    const limiter = findWidthLimiter(username.element, layoutRules)
    const passwordLimiter = findWidthLimiter(passwordInput(wrapper).element, layoutRules)

    expect(limiter).not.toBeNull()
    expect(passwordLimiter).not.toBeNull()
    expect(hasWidthLimit340(limiter!, layoutRules)).toBe(true)
    expect(hasWidthLimit340(passwordLimiter!, layoutRules)).toBe(true)
    const form = wrapper.get('.auth-form').element
    expect(hasFullWidth(limiter!, layoutRules) || hasFullWidth(form, layoutRules)).toBe(true)
    expect(hasFullWidth(submit.element, controlRules)).toBe(true)
    expect(
      limiter!.contains(submit.element)
      || (hasWidthLimit340(submit.element, controlRules) && hasFullWidth(submit.element, controlRules)),
    ).toBe(true)

    const card = wrapper.get('.project-banner__card').element
    expect(horizontalPadding(card, bannerStyle.rules)).toBe(72)

    const tablist = wrapper.get('[role="tablist"]').element
    expect(offsetTopWithin(card, tablist, layoutRules)).toBeCloseTo(104, 0)
    expect(offsetTopWithin(card, titleElement(wrapper).element, layoutRules)).toBeCloseTo(36, 0)
    expect(
      offsetTopWithin(
        card,
        requireTextLeaf(wrapper, 'Войдите в аккаунт, чтобы играть на сервере').element,
        layoutRules,
      ),
    ).toBeCloseTo(70, 0)

    wrapper.unmount()
  })

  it('TC-3: hides the password input behind a show toggle and opens the auth slot with the form title', async () => {
    const wrapper = mountFrame({ width: 1000 })
    const title = titleElement(wrapper)
    const content = wrapper.get('.project-banner__content').element
    let current: Element | null = title.element
    while (current !== null && current !== content) {
      expect(current.parentElement?.firstElementChild).toBe(current)
      current = current.parentElement
    }
    expect(current).toBe(content)

    const { input } = labelAndInput(wrapper, 'Пароль')
    expect(input.attributes('type')).toBe('password')
    const toggle = wrapper.findAll('button').find((button) => button.attributes('aria-label') === 'Показать пароль')
    expect(toggle).toBeDefined()
    await toggle!.trigger('click')
    expect(input.attributes('type')).toBe('text')
    expect(toggle!.attributes('aria-label')).toBe('Скрыть пароль')
    await toggle!.trigger('click')
    expect(input.attributes('type')).toBe('password')

    wrapper.unmount()
  })

  it('TC-4: enables the login button at four login characters and six password characters and submits on click', async () => {
    prepareProject(true)
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })
    const username = usernameInput(wrapper)
    const password = passwordInput(wrapper)

    await username.setValue('abcd')
    await password.setValue('123456')
    await nextTick()

    const submit = findButton(wrapper, 'Войти')
    expect(submit.attributes('disabled')).toBeUndefined()
    expect(submit.attributes('type')).toBe('submit')
    await wrapper.get('form').trigger('submit')
    await flushPromises()

    expect(wrapper.findComponent(AuthForm).emitted('submit')).toHaveLength(1)
    expect(authLogin).toHaveBeenCalledWith('proj', 'abcd', '123456', false)

    wrapper.unmount()
  })

  it('TC-5: disables the login button and shows minimum-length hints under the fields for a short login and password', async () => {
    prepareProject(true)
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })
    const username = usernameInput(wrapper)
    const password = passwordInput(wrapper)

    await username.setValue('abc')
    await password.setValue('12345')
    await nextTick()

    const submit = findButton(wrapper, 'Войти')
    expect(submit.attributes('disabled')).toBeDefined()

    const loginHintText = minLengthMessage(MIN_LOGIN_LENGTH)
    const passwordHintText = minLengthMessage(MIN_PASSWORD_LENGTH)
    expect(wrapper.text()).toContain(loginHintText)
    expect(wrapper.text()).toContain(passwordHintText)

    const loginHint = requireTextLeaf(wrapper, loginHintText)
    const passwordHint = requireTextLeaf(wrapper, passwordHintText)
    expect(username.element.compareDocumentPosition(loginHint.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(password.element.compareDocumentPosition(passwordHint.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(wrapper.get('.auth-form').element.contains(loginHint.element)).toBe(true)
    expect(wrapper.get('.auth-form').element.contains(passwordHint.element)).toBe(true)

    wrapper.unmount()
  })

  it('TC-6: shows the server login error under the fields in a polite live region and keeps the entered credentials', async () => {
    const serverError = 'Ответ сервера об ошибке входа'
    prepareProject(true)
    vi.mocked(authLogin).mockRejectedValueOnce({ code: 'bad_credentials', message: serverError })
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })
    const username = usernameInput(wrapper)
    const password = passwordInput(wrapper)

    await username.setValue('abcd')
    await password.setValue('123456')
    await nextTick()
    await wrapper.get('form').trigger('submit')
    await flushPromises()

    expect(wrapper.text()).toContain(serverError)
    const error = requireTextLeaf(wrapper, serverError)
    expect(password.element.compareDocumentPosition(error.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    const liveRegion = error.element.closest('[aria-live="polite"]')
    expect(liveRegion).not.toBeNull()
    expect((username.element as HTMLInputElement).value).toBe('abcd')
    expect((password.element as HTMLInputElement).value).toBe('123456')

    wrapper.unmount()
  })

  it('TC-11: shows the back button only when isBack is set and emits back on click', async () => {
    const hidden = mount(AuthForm, { props: authFormProps({ isBack: false }) })
    expect(hasButton(hidden, 'Назад к аккаунтам')).toBe(false)
    hidden.unmount()

    const shown = mount(AuthForm, { props: authFormProps({ isBack: true }) })
    const back = findButton(shown, 'Назад к аккаунтам')
    expect(back.classes()).toContain('btn-quiet')
    await back.trigger('click')
    expect(shown.emitted('back')).toHaveLength(1)
    shown.unmount()

    prepareProject(true)
    const widgetWithoutBack = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB, showBack: false } })
    expect(hasButton(widgetWithoutBack, 'Назад к аккаунтам')).toBe(false)
    widgetWithoutBack.unmount()

    prepareProject(true)
    const widgetWithBack = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB, showBack: true } })
    await findButton(widgetWithBack, 'Назад к аккаунтам').trigger('click')
    expect(widgetWithBack.emitted('back')).toHaveLength(1)
    widgetWithBack.unmount()

    setActivePinia(createPinia())
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    core.setProjectConfig(makeProjectConfig({ projectName: 'proj', online: true }))
    const accounts = useAccountsStore()
    const { result: page, unmount } = withSetup(() => useAccountsPage({ withReadiness: false, withCharacter: false }))
    await flushPromises()
    expect(page.showBack.value).toBe(false)
    accounts.setLogins('proj', ['alice'])
    expect(page.showBack.value).toBe(true)
    accounts.setLogins('proj', [])
    accounts.session = { uuid: 'u-1', username: 'alice' }
    expect(page.showBack.value).toBe(true)
    unmount()
  })

  it('TC-17: keeps the 340 limit with full width inside the banner at 1000 and 488 and does not switch to a narrow layout', () => {
    for (const width of [1000, 488]) {
      const wrapper = mountFrame({ width })
      const username = usernameInput(wrapper)
      const submit = findButton(wrapper, 'Войти')
      const limiter = findWidthLimiter(username.element, layoutRules)
      const passwordLimiter = findWidthLimiter(passwordInput(wrapper).element, layoutRules)

      expect(limiter, `ширина баннера ${width}`).not.toBeNull()
      expect(passwordLimiter, `ширина баннера ${width}`).not.toBeNull()
      expect(hasWidthLimit340(limiter!, layoutRules)).toBe(true)
      expect(hasWidthLimit340(passwordLimiter!, layoutRules)).toBe(true)
      expect(hasFullWidth(limiter!, layoutRules) || hasFullWidth(wrapper.get('.auth-form').element, layoutRules)).toBe(true)
      expect(
        limiter!.contains(submit.element)
        || (hasWidthLimit340(submit.element, controlRules) && hasFullWidth(submit.element, controlRules)),
      ).toBe(true)
      expect(horizontalPadding(wrapper.get('.project-banner__card').element, bannerStyle.rules)).toBe(72)
      expect(wrapper.findAll('label').some((item) => normalize(item.text()) === 'Никнейм')).toBe(true)

      wrapper.unmount()
    }

    expect(formStyle.css).not.toMatch(/@(?:media|container)/)
    expect(tabsStyle.css).not.toMatch(/@(?:media|container)/)
  })
})
