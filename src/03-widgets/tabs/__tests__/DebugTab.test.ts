import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { computed, nextTick, ref, type ComputedRef, type Ref } from 'vue'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { resolveNavigation } from '@/04-features'

import { formatCount, type ConsoleLog } from '@/06-shared'

interface SessionTab {
  name: string
  isLive: boolean
}

interface ConsoleOptions {
  logs?: ConsoleLog[]
  sessionTabs?: SessionTab[]
  activeSession?: string | null
  activeLogs?: ConsoleLog[]
  filteredLogs?: ConsoleLog[]
  searchQuery?: string
  onlyErrors?: boolean
  streamError?: string
}

interface ConsoleMock {
  logs: Ref<ConsoleLog[]>
  sessionTabs: Ref<SessionTab[]>
  activeSession: Ref<string | null>
  activeLogs: Ref<ConsoleLog[]>
  filteredLogs: Ref<ConsoleLog[]>
  searchQuery: Ref<string>
  onlyErrors: Ref<boolean>
  linesCount: ComputedRef<number>
  streamError: Ref<string>
  startConsoleStream: Mock<() => Promise<void>>
  handleCopy: Mock<() => Promise<void>>
  closeSession: Mock<(name: string) => void>
}

interface KillMock {
  isGameRunning: Ref<boolean>
  isKilling: Ref<boolean>
  killGame: Mock<() => Promise<void>>
}

class ResizeObserverStub {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
}

const featuresMock = vi.hoisted(() => ({
  useDebugConsole: vi.fn(),
  useKillGame: vi.fn(),
}))

vi.mock('@/04-features', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/04-features')>()),
  useDebugConsole: featuresMock.useDebugConsole,
  useKillGame: featuresMock.useKillGame,
}))

import DebugTab from '../DebugTab.vue'

const SAMPLE_LOG: ConsoleLog = { line: 'log line', isError: false, session: null }

const LINE_FORMS = { one: 'строка', few: 'строки', many: 'строк' }

const debugTabSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/DebugTab.vue'), 'utf-8')
const debugSessionTabsSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/DebugSessionTabs.vue'), 'utf-8')
const debugLogListSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/DebugLogList.vue'), 'utf-8')
const pillSource = readFileSync(join(process.cwd(), 'src/03-widgets/common/Pill.vue'), 'utf-8')
const debugSources = [debugTabSource, debugSessionTabsSource, debugLogListSource]

const extractStyle = (source: string): string => {
  const start = source.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден')
  const open = source.indexOf('>', start)
  const end = source.indexOf('</style>', open)
  if (open < 0 || end < 0) throw new Error('Стилевой блок не закрыт')
  return source.slice(open + 1, end)
}

const compileStyle = (source: string): string => {
  const scss = extractStyle(source).replace(/@\//g, 'src/')
  return compileString(scss, { loadPaths: [process.cwd()] }).css
}

const compileDebugStyle = (): string => [debugTabSource, debugSessionTabsSource, debugLogListSource, pillSource]
  .map((source) => compileStyle(source))
  .join('\n')

interface CssRule {
  selector: string
  declarations: Map<string, string>
}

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

const parseCssRules = (css: string): CssRule[] => {
  const rules: CssRule[] = []
  let index = 0
  while (index < css.length) {
    const open = css.indexOf('{', index)
    if (open < 0) break
    const rawSelector = css.slice(index, open).trim()
    let depth = 1
    let cursor = open + 1
    while (cursor < css.length && depth > 0) {
      if (css[cursor] === '{') depth += 1
      else if (css[cursor] === '}') depth -= 1
      cursor += 1
    }
    const body = css.slice(open + 1, cursor - 1)
    index = cursor
    if (rawSelector.startsWith('@media') || rawSelector.startsWith('@supports')) {
      rules.push(...parseCssRules(body))
      continue
    }
    if (rawSelector.startsWith('@')) continue
    for (const selector of rawSelector.split(',')) {
      const trimmed = selector.trim()
      if (trimmed !== '') rules.push({ selector: trimmed, declarations: parseDeclarations(body) })
    }
  }
  return rules
}

let styleRules: CssRule[] = []
let debugTabCss = ''

const matchesSelector = (element: Element, selector: string): boolean => {
  if (selector.includes('::')) return false
  if (selector.includes(':') && !selector.includes(':not(')) return false
  try {
    return element.matches(selector)
  } catch {
    return false
  }
}

const stylesFor = (element: Element): Map<string, string> => {
  const styles = new Map<string, string>()
  for (const rule of styleRules) {
    if (!matchesSelector(element, rule.selector)) continue
    for (const [property, value] of rule.declarations) styles.set(property, value)
  }
  const inline = element.getAttribute('style')
  if (inline !== null) {
    for (const [property, value] of parseDeclarations(inline)) styles.set(property, value)
  }
  return styles
}

const effectiveColor = (element: Element): string => {
  let current: Element | null = element
  while (current !== null) {
    const color = stylesFor(current).get('color')
    if (color !== undefined) return color
    current = current.parentElement
  }
  return ''
}

const effectiveProperty = (element: Element, properties: string[]): string => {
  let current: Element | null = element
  while (current !== null) {
    const styles = stylesFor(current)
    for (const property of properties) {
      const value = styles.get(property)
      if (value !== undefined) return value
    }
    current = current.parentElement
  }
  return ''
}

const hasBackgroundToken = (element: Element, token: string): boolean => {
  const styles = stylesFor(element)
  const value = `${styles.get('background') ?? ''} ${styles.get('background-color') ?? ''}`
  return value.includes(`var(${token})`)
}

const hasColorToken = (root: Element, token: string): boolean => {
  for (const element of [root, ...root.querySelectorAll('*')]) {
    if (effectiveColor(element).includes(`var(${token})`)) return true
  }
  return false
}

const normalized = (value: string): string => value.replace(/\s+/g, ' ').trim()

const createConsoleMock = (options: ConsoleOptions = {}): ConsoleMock => {
  const logs = ref<ConsoleLog[]>(options.logs ?? [])
  const filteredLogs = ref<ConsoleLog[]>(options.filteredLogs ?? options.logs ?? [])
  return {
    logs,
    sessionTabs: ref<SessionTab[]>(options.sessionTabs ?? []),
    activeSession: ref<string | null>(options.activeSession ?? null),
    activeLogs: ref<ConsoleLog[]>(options.activeLogs ?? options.logs ?? []),
    filteredLogs,
    searchQuery: ref<string>(options.searchQuery ?? ''),
    onlyErrors: ref<boolean>(options.onlyErrors ?? false),
    linesCount: computed((): number => filteredLogs.value.length),
    streamError: ref<string>(options.streamError ?? ''),
    startConsoleStream: vi.fn<() => Promise<void>>().mockResolvedValue(undefined),
    handleCopy: vi.fn<() => Promise<void>>().mockResolvedValue(undefined),
    closeSession: vi.fn<(name: string) => void>(),
  }
}

const createKillMock = (options: { isGameRunning?: boolean; isKilling?: boolean } = {}): KillMock => ({
  isGameRunning: ref<boolean>(options.isGameRunning ?? false),
  isKilling: ref<boolean>(options.isKilling ?? false),
  killGame: vi.fn<() => Promise<void>>().mockResolvedValue(undefined),
})

const mountTab = (
  consoleMock: ConsoleMock = createConsoleMock(),
  killMock: KillMock = createKillMock(),
): VueWrapper => {
  featuresMock.useDebugConsole.mockReset().mockImplementation(() => consoleMock)
  featuresMock.useKillGame.mockReset().mockImplementation(() => killMock)
  return mount(DebugTab)
}

type ButtonWrapper = Omit<DOMWrapper<Element>, 'exists'>

const findButton = (root: VueWrapper | ButtonWrapper, text: string): ButtonWrapper => {
  const buttons: ButtonWrapper[] = root.findAll('button')
  const button = buttons.find((item) => normalized(item.text()) === text || item.attributes('aria-label') === text)
  if (button === undefined) throw new Error(`Кнопка ${text} не найдена`)
  return button
}

const rowContaining = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const row = wrapper.findAll('.debug-log-list__line').find((item) => normalized(item.text()).includes(text))
  if (row === undefined) throw new Error(`Строка с текстом ${text} не найдена`)
  return row
}

const elementsWithExactText = (root: Element, text: string): Element[] => {
  const candidates = Array.from(root.querySelectorAll('*')).filter((element) => element.children.length === 0)
  return [root, ...candidates].filter((element) => (element.textContent ?? '').trim() === text && element.children.length === 0)
}

const visualSignature = (tab: Element): string => {
  const elements = [tab, tab.parentElement].filter((element): element is Element => element !== null)
  return elements
    .map((element) =>
      [...stylesFor(element).entries()]
        .map(([property, value]) => `${property}:${value}`)
        .sort()
        .join(';'),
    )
    .join('|')
}

const makeLog = (line: string, overrides: Partial<ConsoleLog> = {}): ConsoleLog => ({
  line,
  isError: false,
  session: null,
  ...overrides,
})

const prepareScrollElement = (
  wrapper: VueWrapper,
  geometry: { clientHeight: number; scrollHeight: number; scrollTop?: number },
): HTMLElement => {
  const element = wrapper.get('.debug-log-list__scroll').element as HTMLElement
  Object.defineProperty(element, 'clientHeight', { configurable: true, get: (): number => geometry.clientHeight })
  Object.defineProperty(element, 'scrollHeight', { configurable: true, get: (): number => geometry.scrollHeight })
  element.scrollTop = geometry.scrollTop ?? 0
  return element
}

const isAutoScrollOff = (wrapper: VueWrapper): boolean => {
  const button = findButton(wrapper, 'К последней строке')
  return button.classes().some((name) => name.includes('off')) || button.attributes('aria-pressed') === 'false'
}

let scrollAttempts: number[] = []
let scrollBehaviors: (ScrollBehavior | undefined)[] = []

const originalRect = HTMLElement.prototype.getBoundingClientRect
const originalScrollTo = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'scrollTo')
const originalClientHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight')
const originalScrollHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'scrollHeight')

beforeAll((): void => {
  debugTabCss = compileDebugStyle()
  styleRules = parseCssRules(debugTabCss)
})

afterAll((): void => {
  HTMLElement.prototype.getBoundingClientRect = originalRect
  if (originalScrollTo === undefined) Reflect.deleteProperty(HTMLElement.prototype, 'scrollTo')
  else Object.defineProperty(HTMLElement.prototype, 'scrollTo', originalScrollTo)
  if (originalClientHeight === undefined) Reflect.deleteProperty(HTMLElement.prototype, 'clientHeight')
  else Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight)
  if (originalScrollHeight === undefined) Reflect.deleteProperty(HTMLElement.prototype, 'scrollHeight')
  else Object.defineProperty(HTMLElement.prototype, 'scrollHeight', originalScrollHeight)
})

beforeEach((): void => {
  vi.stubGlobal('ResizeObserver', ResizeObserverStub)
  featuresMock.useDebugConsole.mockReset()
  featuresMock.useKillGame.mockReset()
  scrollAttempts = []
  scrollBehaviors = []
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
    configurable: true,
    get(): number {
      return 400
    },
  })
  Object.defineProperty(HTMLElement.prototype, 'scrollHeight', {
    configurable: true,
    get(): number {
      return 1200
    },
  })
  HTMLElement.prototype.getBoundingClientRect = function mockRect(this: HTMLElement): DOMRect {
    const isRow = this.classList.contains('debug-log-list__line')
    const width = isRow ? 800 : 0
    const height = isRow ? 22 : 0
    return {
      x: 0,
      y: 0,
      width,
      height,
      top: 0,
      right: width,
      bottom: height,
      left: 0,
      toJSON: (): Record<string, never> => ({}),
    }
  }
  Object.defineProperty(HTMLElement.prototype, 'scrollTo', {
    configurable: true,
    writable: true,
    value: function scrollToStub(this: HTMLElement, options?: ScrollToOptions | number, y?: number): void {
      const top = typeof options === 'number' ? y : options?.top
      if (typeof top === 'number') {
        scrollAttempts.push(top)
        scrollBehaviors.push(typeof options === 'object' ? options?.behavior : undefined)
        this.scrollTop = top
      }
    },
  })
})

afterEach((): void => {
  vi.unstubAllGlobals()
  HTMLElement.prototype.getBoundingClientRect = originalRect
})

describe('DebugTab', () => {
  it('exposes the log viewport as a keyboard-focusable log region', () => {
    const wrapper = mountTab(createConsoleMock({ logs: [SAMPLE_LOG] }))
    const viewport = wrapper.find('.debug-log-list__scroll')

    expect(viewport.exists()).toBe(true)
    expect(viewport.attributes('role')).toBe('log')
    expect(viewport.attributes('tabindex')).toBe('0')

    wrapper.unmount()
  })

  it('keeps the search input labelled and the error filter a checkbox', () => {
    const wrapper = mountTab(createConsoleMock({ logs: [SAMPLE_LOG] }))

    expect(wrapper.find('.debug-tab__search').attributes('aria-label')).toBe('Поиск по логам')
    const input = wrapper.get('.debug-tab__errors-toggle input[type="checkbox"]')
    expect((input.element as HTMLInputElement).checked).toBe(false)

    wrapper.unmount()
  })

  it('TC-1: opens with the Дебаг header, subtitle and framed sections on shared tokens', () => {
    const wrapper = mountTab()
    const title = wrapper.get('h2')
    const tablist = wrapper.get('[role="tablist"]')
    const actions = wrapper.get('.debug-tab__actions')

    expect(title.text()).toBe('Дебаг')
    expect(normalized(wrapper.text())).toContain('Логи лаунчера и игры по потокам')
    expect(title.element.compareDocumentPosition(tablist.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    const search = wrapper.get('input[aria-label="Поиск по логам"]')
    const toggle = wrapper.get('.debug-tab__errors-toggle')
    const toggleInput = toggle.get('input[type="checkbox"]')
    const panel = wrapper.get('.debug-log-list__empty')
    expect((toggleInput.element as HTMLInputElement).checked).toBe(false)
    expect(tablist.element.compareDocumentPosition(search.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(search.element.compareDocumentPosition(toggle.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(toggle.element.compareDocumentPosition(panel.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(panel.element.compareDocumentPosition(actions.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    for (const source of debugSources) {
      expect(source).not.toContain('--debug-')
      expect(extractStyle(source)).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
    }
    for (const token of [
      '--surface-subtle',
      '--border-subtle',
      '--radius-card',
      '--error-bg',
      '--error',
      '--accent-text',
      '--login-text-primary',
      '--login-text-secondary',
      '--login-text-muted',
    ]) {
      expect(debugTabCss, token).toContain(`var(${token})`)
    }

    wrapper.unmount()
  })

  it('TC-2: renders stream chips with a close cross on closed sessions and switches streams', async () => {
    const consoleMock = createConsoleMock({
      sessionTabs: [
        { name: 'Cordelia', isLive: false },
        { name: 'Steve', isLive: true },
      ],
    })
    const wrapper = mountTab(consoleMock)
    const tablist = wrapper.get('[role="tablist"]')
    const tabs = tablist.findAll('[role="tab"]')

    expect(tabs.map((tab) => normalized(tab.text()))).toEqual(['Все', 'Cordelia', 'Steve'])
    expect(tablist.findAll('.pill')).toHaveLength(3)
    expect(tablist.get('.pill--active').text()).toBe('Все')
    expect(tabs[0]?.attributes('aria-selected')).toBe('true')
    expect(tabs[1]?.attributes('aria-selected')).toBe('false')
    expect(visualSignature(tabs[0]!.element)).not.toBe(visualSignature(tabs[1]!.element))
    const closeCross = tablist.get('[aria-label="Закрыть лог сессии Cordelia"]')
    expect(closeCross.classes()).toContain('icon-button')
    expect(tablist.find('[aria-label="Закрыть лог сессии Steve"]').exists()).toBe(false)

    await tabs[1]?.trigger('click')

    expect(consoleMock.activeSession.value).toBe('Cordelia')
    expect(tabs[1]?.attributes('aria-selected')).toBe('true')
    expect(tabs[0]?.attributes('aria-selected')).toBe('false')
    expect(visualSignature(tabs[1]!.element)).not.toBe(visualSignature(tabs[0]!.element))

    await tabs[0]?.trigger('click')

    expect(consoleMock.activeSession.value).toBeNull()
    expect(tabs[0]?.attributes('aria-selected')).toBe('true')

    await tabs[1]?.trigger('click')

    consoleMock.closeSession.mockImplementation((name: string): void => {
      consoleMock.sessionTabs.value = consoleMock.sessionTabs.value.filter((tab) => tab.name !== name)
      if (consoleMock.activeSession.value === name) consoleMock.activeSession.value = null
    })
    await tablist.get('[aria-label="Закрыть лог сессии Cordelia"]').trigger('click')

    expect(consoleMock.closeSession).toHaveBeenCalledWith('Cordelia')
    await nextTick()
    expect(wrapper.get('[role="tab"][aria-selected="true"]').text()).toBe('Все')

    wrapper.unmount()
  })

  it('TC-2b: moves roving focus across session tabs with arrow keys, Home and End', async () => {
    const consoleMock = createConsoleMock({
      sessionTabs: [
        { name: 'Cordelia', isLive: false },
        { name: 'Steve', isLive: true },
        { name: 'Alex', isLive: false },
      ],
    })
    featuresMock.useDebugConsole.mockReset().mockImplementation(() => consoleMock)
    featuresMock.useKillGame.mockReset().mockImplementation(() => createKillMock())
    const wrapper = mount(DebugTab, { attachTo: document.body })
    const tablist = wrapper.get('[role="tablist"]')
    const tabs = tablist.findAll('[role="tab"]')
    const ids = tabs.map((tab) => tab.attributes('id'))

    expect(tabs.map((tab) => normalized(tab.text()))).toEqual(['Все', 'Cordelia', 'Steve', 'Alex'])
    for (const id of ids) {
      expect(typeof id).toBe('string')
      expect(id).not.toBe('')
    }
    expect(new Set(ids).size).toBe(ids.length)
    expect(tabs[0]?.attributes('tabindex')).toBe('0')
    expect(tabs.slice(1).every((tab) => tab.attributes('tabindex') === '-1')).toBe(true)

    ;(tabs[0]!.element as HTMLElement).focus()
    await tabs[0]!.trigger('keydown', { key: 'ArrowRight' })

    expect(consoleMock.activeSession.value).toBe('Cordelia')
    expect(document.activeElement?.id).toBe(ids[1])
    expect(tabs[1]?.attributes('aria-selected')).toBe('true')
    expect(tabs[1]?.attributes('tabindex')).toBe('0')
    expect(tabs[0]?.attributes('tabindex')).toBe('-1')

    await tabs[1]!.trigger('keydown', { key: 'ArrowRight' })
    expect(consoleMock.activeSession.value).toBe('Steve')
    expect(document.activeElement?.id).toBe(ids[2])

    await tabs[2]!.trigger('keydown', { key: 'ArrowRight' })
    expect(consoleMock.activeSession.value).toBe('Alex')
    expect(document.activeElement?.id).toBe(ids[3])

    await tabs[3]!.trigger('keydown', { key: 'ArrowRight' })
    expect(consoleMock.activeSession.value).toBeNull()
    expect(document.activeElement?.id).toBe(ids[0])

    await tabs[0]!.trigger('keydown', { key: 'ArrowLeft' })
    expect(consoleMock.activeSession.value).toBe('Alex')
    expect(document.activeElement?.id).toBe(ids[3])
    expect(tabs[3]?.attributes('aria-selected')).toBe('true')

    await tabs[3]!.trigger('keydown', { key: 'Home' })
    expect(consoleMock.activeSession.value).toBeNull()
    expect(document.activeElement?.id).toBe(ids[0])
    expect(tabs[0]?.attributes('aria-selected')).toBe('true')

    await tabs[0]!.trigger('keydown', { key: 'End' })
    expect(consoleMock.activeSession.value).toBe('Alex')
    expect(document.activeElement?.id).toBe(ids[3])
    expect(tabs[3]?.attributes('aria-selected')).toBe('true')

    await tabs[1]!.trigger('click')
    expect(consoleMock.activeSession.value).toBe('Cordelia')
    expect(tabs[1]?.attributes('aria-selected')).toBe('true')

    wrapper.unmount()
  })

  it('TC-3: binds the search input, the error toggle and the formatted result count', async () => {
    const logs = [
      makeLog('12:41:02.114 INFO mod loaded'),
      makeLog('12:41:03.004 ERROR mod failed', { isError: true }),
      makeLog('12:41:04.000 INFO another'),
    ]
    const consoleMock = createConsoleMock({ logs, filteredLogs: logs.slice(0, 2) })
    const wrapper = mountTab(consoleMock)
    const search = wrapper.get('input[aria-label="Поиск по логам"]')
    const toggle = wrapper.get('.debug-tab__errors-toggle input[type="checkbox"]')

    await search.setValue('mod')
    expect(consoleMock.searchQuery.value).toBe('mod')

    expect((toggle.element as HTMLInputElement).checked).toBe(false)
    await toggle.setValue(true)
    expect(consoleMock.onlyErrors.value).toBe(true)
    expect((toggle.element as HTMLInputElement).checked).toBe(true)

    const expected = normalized(formatCount(2, LINE_FORMS))
    expect(normalized(wrapper.get('.debug-tab__actions').text())).toContain(expected)

    wrapper.unmount()
  })

  it('TC-4: shows time, level and text columns and colours ERROR, isError and WARN lines', async () => {
    const logs = [
      makeLog('12:41:02.114 INFO [launch.config] профиль Cordelia'),
      makeLog('12:41:03.004 WARN [mods.download] зеркало не ответило'),
      makeLog('12:41:06.018 ERROR [sync.download] хеш не совпал'),
      makeLog('12:41:07.000 INFO [render] texture missing', { isError: true }),
      makeLog('[main] launched'),
    ]
    const wrapper = mountTab(createConsoleMock({ logs }))
    await flushPromises()
    const rows = wrapper.findAll('.debug-log-list__line')

    expect(rows).toHaveLength(logs.length)

    const infoRow = rowContaining(wrapper, '[launch.config] профиль Cordelia')
    expect(normalized(infoRow.text())).toContain('12:41:02.114')
    expect(normalized(infoRow.text())).toContain('INFO')
    expect(normalized(infoRow.get('.debug-log-list__text').text())).toBe('[launch.config] профиль Cordelia')
    const [timeElement] = elementsWithExactText(infoRow.element, '12:41:02.114')
    expect(timeElement).toBeDefined()
    if (timeElement === undefined) throw new Error('Колонка времени не найдена')
    expect(effectiveColor(timeElement)).toContain('var(--login-text-muted)')
    const infoText = infoRow.get('.debug-log-list__text').element
    expect(effectiveColor(infoText)).toMatch(/var\(--login-text-(primary|secondary)\)/)

    const warnRow = rowContaining(wrapper, '[mods.download] зеркало не ответило')
    expect(normalized(warnRow.get('.debug-log-list__text').text())).toBe('[mods.download] зеркало не ответило')
    const [warnLevel] = elementsWithExactText(warnRow.element, 'WARN')
    expect(warnLevel).toBeDefined()
    if (warnLevel === undefined) throw new Error('Уровень WARN не найден')
    expect(effectiveColor(warnLevel)).toContain('var(--accent-text)')

    const errorRow = rowContaining(wrapper, '[sync.download] хеш не совпал')
    expect(normalized(errorRow.get('.debug-log-list__text').text())).toBe('[sync.download] хеш не совпал')
    expect(hasBackgroundToken(errorRow.element, '--error-bg')).toBe(true)
    expect(hasColorToken(errorRow.element, '--error')).toBe(true)

    const isErrorRow = rowContaining(wrapper, '[render] texture missing')
    expect(hasBackgroundToken(isErrorRow.element, '--error-bg')).toBe(true)
    expect(hasColorToken(isErrorRow.element, '--error')).toBe(true)

    const fallbackRow = rowContaining(wrapper, '[main] launched')
    expect(normalized(fallbackRow.get('.debug-log-list__text').text())).toBe('[main] launched')
    expect(normalized(fallbackRow.text())).toBe('[main] launched')
    expect(hasBackgroundToken(fallbackRow.element, '--error-bg')).toBe(false)
    expect(effectiveColor(fallbackRow.get('.debug-log-list__text').element)).toMatch(/var\(--login-text-(primary|secondary)\)/)

    expect(debugTabCss).toContain('var(--font-mono)')
    expect(debugTabCss).toContain('var(--text-mono)')

    wrapper.unmount()
  })

  it('TC-6: moves to the last line, keeps auto-scroll on new lines and turns it off on manual scroll', async () => {
    const logs = Array.from({ length: 60 }, (_, index) => makeLog(`12:00:00.000 INFO line ${index}`))
    const consoleMock = createConsoleMock({ logs })
    const wrapper = mountTab(consoleMock)
    await flushPromises()
    const scrollElement = prepareScrollElement(wrapper, { clientHeight: 400, scrollHeight: 1200, scrollTop: 0 })
    scrollAttempts = []

    const goto = findButton(wrapper, 'К последней строке')
    expect(goto.attributes('disabled')).toBeUndefined()
    await goto.trigger('click')
    await flushPromises()

    expect(scrollAttempts.length).toBeGreaterThan(0)
    expect(scrollAttempts[scrollAttempts.length - 1]).toBeGreaterThanOrEqual(800)
    expect(isAutoScrollOff(wrapper)).toBe(false)

    scrollAttempts = []
    consoleMock.filteredLogs.value = [...consoleMock.filteredLogs.value, makeLog('12:00:01.000 INFO new line')]
    await flushPromises()

    expect(scrollAttempts.length).toBeGreaterThan(0)
    expect(scrollAttempts[scrollAttempts.length - 1]).toBeGreaterThanOrEqual(800)

    scrollElement.scrollTop = 0
    await wrapper.get('.debug-log-list__scroll').trigger('scroll')
    await nextTick()

    expect(isAutoScrollOff(wrapper)).toBe(true)

    scrollAttempts = []
    consoleMock.filteredLogs.value = [...consoleMock.filteredLogs.value, makeLog('12:00:02.000 INFO another line')]
    await flushPromises()

    expect(scrollAttempts).toEqual([])

    await goto.trigger('click')
    await flushPromises()

    expect(isAutoScrollOff(wrapper)).toBe(false)
    expect(scrollAttempts.length).toBeGreaterThan(0)

    wrapper.unmount()
  })

  it('TC-6: jumps to the last line without smooth scrolling when opening with existing logs', async () => {
    const logs = Array.from({ length: 60 }, (_, index) => makeLog(`12:00:00.000 INFO line ${index}`))
    const wrapper = mountTab(createConsoleMock({ logs }))

    await flushPromises()

    expect(scrollAttempts.length).toBeGreaterThan(0)
    expect(scrollBehaviors).toContain('instant')
    expect(scrollBehaviors).not.toContain('smooth')

    wrapper.unmount()
  })

  it('TC-7: copies filtered lines through handleCopy and disables copy on an empty filter result', async () => {
    const logs = [makeLog('12:41:02.114 INFO ready')]
    const consoleMock = createConsoleMock({ logs })
    const wrapper = mountTab(consoleMock)
    const copy = findButton(wrapper, 'Копировать')

    expect(copy.attributes('disabled')).toBeUndefined()
    await copy.trigger('click')
    expect(consoleMock.handleCopy).toHaveBeenCalledTimes(1)
    wrapper.unmount()

    const emptyWrapper = mountTab(createConsoleMock({ logs, activeLogs: logs, filteredLogs: [] }))
    expect(findButton(emptyWrapper, 'Копировать').attributes('disabled')).toBeDefined()
    emptyWrapper.unmount()
  })

  it('TC-8: kills the game only while it is running and shows the pending label', async () => {
    const killMock = createKillMock({ isGameRunning: true })
    const wrapper = mountTab(createConsoleMock(), killMock)
    const kill = findButton(wrapper, 'Убить процесс')

    expect(kill.attributes('disabled')).toBeUndefined()
    await kill.trigger('click')
    expect(killMock.killGame).toHaveBeenCalledTimes(1)

    killMock.isKilling.value = true
    await nextTick()
    const killing = findButton(wrapper, 'Завершаем...')
    expect(killing.attributes('disabled')).toBeDefined()

    killMock.isKilling.value = false
    killMock.isGameRunning.value = false
    await nextTick()
    expect(findButton(wrapper, 'Убить процесс').attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('TC-9: shows the streaming error plaque above the log and retries with loading and updated reasons', async () => {
    let resolveRetry: () => void = () => {}
    const consoleMock = createConsoleMock({
      logs: [makeLog('12:41:02.114 INFO ready')],
      streamError: 'соединение закрыто',
    })
    consoleMock.startConsoleStream.mockImplementation(() => {
      consoleMock.streamError.value = ''
      return new Promise<void>((resolve) => {
        resolveRetry = resolve
      })
    })
    const wrapper = mountTab(consoleMock)
    const alert = wrapper.get('[role="alert"]')
    const viewport = wrapper.get('.debug-log-list__scroll')

    expect(normalized(alert.text())).toContain('Стриминг логов недоступен: соединение закрыто')
    expect(alert.element.compareDocumentPosition(viewport.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    await findButton(alert, 'Повторить').trigger('click')
    expect(consoleMock.startConsoleStream).toHaveBeenCalledTimes(1)
    await nextTick()

    const busyRetry = findButton(wrapper.get('[role="alert"]'), 'Повторить')
    expect(busyRetry.attributes('disabled')).toBeDefined()
    expect(busyRetry.attributes('aria-busy')).toBe('true')
    await busyRetry.trigger('click')
    expect(consoleMock.startConsoleStream).toHaveBeenCalledTimes(1)

    expect(wrapper.find('[role="alert"]').exists()).toBe(true)
    resolveRetry()
    await flushPromises()
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    wrapper.unmount()

    const failingMock = createConsoleMock({ streamError: 'соединение закрыто' })
    failingMock.startConsoleStream.mockImplementation(async (): Promise<void> => {
      failingMock.streamError.value = 'таймаут'
    })
    const failingWrapper = mountTab(failingMock)
    await findButton(failingWrapper.get('[role="alert"]'), 'Повторить').trigger('click')
    await flushPromises()
    const replaced = normalized(failingWrapper.get('[role="alert"]').text())
    expect(replaced).toContain('Стриминг логов недоступен: таймаут')
    expect(replaced).not.toContain('соединение закрыто')
    failingWrapper.unmount()
  })

  it('TC-10: renders the three empty states without the viewport and with a zero count', () => {
    const noLogsWrapper = mountTab(createConsoleMock({ logs: [], activeLogs: [], filteredLogs: [] }))
    const noLogsEmpty = noLogsWrapper.get('.debug-log-list__empty')
    expect(noLogsEmpty.find('.empty-state__title').text()).toBe('Логов пока нет')
    expect(noLogsEmpty.find('.empty-state__text').text()).toBe('Строки появятся, когда лаунчер или игра что-нибудь запишут')
    expect(normalized(noLogsEmpty.text())).toContain('Логов пока нет')
    expect(normalized(noLogsEmpty.text())).toContain('Строки появятся, когда лаунчер или игра что-нибудь запишут')
    expect(noLogsWrapper.find('.debug-log-list__scroll').exists()).toBe(false)
    expect(normalized(noLogsWrapper.get('.debug-tab__actions').text())).toContain('0 строк')
    noLogsWrapper.unmount()

    const logs = [makeLog('12:41:02.114 INFO ready')]
    const filteredWrapper = mountTab(createConsoleMock({ logs, activeLogs: logs, filteredLogs: [] }))
    expect(normalized(filteredWrapper.get('.debug-log-list__empty').text())).toBe('Под фильтр ничего не подошло')
    expect(filteredWrapper.find('.debug-log-list__scroll').exists()).toBe(false)
    expect(normalized(filteredWrapper.get('.debug-tab__actions').text())).toContain('0 строк')
    filteredWrapper.unmount()

    const sessionWrapper = mountTab(
      createConsoleMock({
        logs,
        sessionTabs: [{ name: 'Steve', isLive: false }],
        activeSession: 'Steve',
        activeLogs: [],
        filteredLogs: [],
      }),
    )
    expect(normalized(sessionWrapper.get('.debug-log-list__empty').text())).toBe('В этой сессии пока нет логов')
    expect(sessionWrapper.find('.debug-log-list__scroll').exists()).toBe(false)
    expect(normalized(sessionWrapper.get('.debug-tab__actions').text())).toContain('0 строк')
    sessionWrapper.unmount()
  })

  it('TC-11: keeps the list virtualized and renders newly arrived lines', async () => {
    expect(debugLogListSource).toContain('@tanstack/vue-virtual')
    const consoleMock = createConsoleMock({ logs: [makeLog('12:41:02.114 INFO old line')] })
    const wrapper = mountTab(consoleMock)
    await nextTick()

    expect(wrapper.findAll('.debug-log-list__line')).toHaveLength(1)

    consoleMock.filteredLogs.value = [...consoleMock.filteredLogs.value, makeLog('12:41:03.000 ERROR live line', { isError: true })]
    await nextTick()

    expect(wrapper.findAll('.debug-log-list__line')).toHaveLength(2)
    expect(rowContaining(wrapper, 'live line').exists()).toBe(true)

    wrapper.unmount()
  })

  it('TC-12: keeps the /debug route and the Дебаг navigation item behind debugMode', () => {
    const routerSource = readFileSync(join(process.cwd(), 'src/01-app/router.ts'), 'utf-8')
    expect(routerSource).toMatch(/path:\s*'\/debug'[\s\S]*?name:\s*'Debug'[\s\S]*?DebugTab\.vue/)

    const visible = resolveNavigation({
      viewport: { width: 1440, height: 900 },
      debugMode: true,
      settings: [],
    })
    const debugItem = visible.navItems.find((item) => item.key === 'debug')
    expect(debugItem).toMatchObject({ label: 'Дебаг', routeName: 'Debug' })

    const hidden = resolveNavigation({
      viewport: { width: 1440, height: 900 },
      debugMode: false,
      settings: [],
    })
    expect(hidden.navItems.some((item) => item.routeName === 'Debug')).toBe(false)
  })

  it('TC-13: wraps a long unbroken line while keeping the time and level columns in place', async () => {
    const longText = 'x'.repeat(400)
    const consoleMock = createConsoleMock({ logs: [makeLog(`12:41:06.018 ERROR ${longText}`)] })
    const wrapper = mountTab(consoleMock)
    await flushPromises()
    const row = wrapper.get('.debug-log-list__line')
    const text = row.get('.debug-log-list__text')

    expect(text.text()).toBe(longText)
    expect(elementsWithExactText(row.element, '12:41:06.018')).toHaveLength(1)
    expect(elementsWithExactText(row.element, 'ERROR')).toHaveLength(1)

    const textStyles = stylesFor(text.element)
    const wrap = effectiveProperty(text.element, ['overflow-wrap', 'word-break'])
    expect(wrap).toMatch(/anywhere|break-word|break-all/)
    expect(textStyles.get('white-space')).not.toBe('nowrap')
    expect(textStyles.get('min-width')).toMatch(/^0(px)?$/)
    const flex = textStyles.get('flex') ?? textStyles.get('flex-grow') ?? ''
    const grid = stylesFor(row.element).get('grid-template-columns') ?? ''
    expect(flex !== '' || grid.includes('1fr')).toBe(true)

    wrapper.unmount()
  })

  it('TC-14: builds the action bar from shared controls and disables goto and copy on an empty result', () => {
    const logs = [makeLog('12:41:02.114 INFO first'), makeLog('12:41:03.004 WARN second')]
    const wrapper = mountTab(createConsoleMock({ logs }))
    const actions = wrapper.get('.debug-tab__actions')
    const goto = findButton(actions, 'К последней строке')
    const copy = findButton(actions, 'Копировать')
    const kill = findButton(actions, 'Убить процесс')

    expect(goto.classes()).toContain('btn-quiet')
    expect(normalized(goto.text())).toBe('К последней строке')
    expect(copy.classes()).toContain('btn-secondary')
    expect(kill.classes()).toContain('btn-danger')
    const icon = goto.find('svg')
    expect(icon.exists()).toBe(true)
    expect(icon.attributes('aria-hidden')).toBe('true')
    expect(copy.find('svg').attributes('aria-hidden')).toBe('true')
    expect(kill.find('svg').attributes('aria-hidden')).toBe('true')
    expect(normalized(actions.text())).toContain(normalized(formatCount(2, LINE_FORMS)))
    expect(goto.element.compareDocumentPosition(copy.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(goto.element.compareDocumentPosition(kill.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    wrapper.unmount()

    const emptyWrapper = mountTab(createConsoleMock({ logs, activeLogs: logs, filteredLogs: [] }))
    const emptyActions = emptyWrapper.get('.debug-tab__actions')
    expect(findButton(emptyActions, 'К последней строке').attributes('disabled')).toBeDefined()
    expect(findButton(emptyActions, 'Копировать').attributes('disabled')).toBeDefined()
    expect(normalized(emptyActions.text())).toContain('0 строк')
    emptyWrapper.unmount()
  })
})
