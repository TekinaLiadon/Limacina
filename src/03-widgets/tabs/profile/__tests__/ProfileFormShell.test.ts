import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import ServerProfileForm from '../ServerProfileForm.vue'
import OfflineProfileForm from '../OfflineProfileForm.vue'
import AddProfileTab from '../../AddProfileTab.vue'
import {
  clearSession,
  createOfflineProfile,
  createServerProfile,
  getLoaderVersions,
  getMinecraftVersions,
} from '@/06-shared/api'

vi.mock('vue-router', () => ({
  useRouter: (): { push: () => void } => ({ push: vi.fn() }),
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
    const next = result.replace(/var\((--[\w-]+)\)/g, (token: string, name: string) => tokenMap.get(name) ?? token)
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

const pageRules = compileRules('src/03-widgets/tabs/AddProfileTab.vue')
const shellRules = compileRules('src/03-widgets/tabs/profile/ProfileFormShell.vue')
const profileRules = [...pageRules, ...shellRules]

const leafIn = (root: Element, text: string): Element | undefined =>
  Array.from(root.querySelectorAll('*'))
    .find((item) =>
      item.children.length === 0
      && normalize(item.textContent ?? '') === text
      && item.tagName !== 'BUTTON')

const requireLeaf = (root: Element, text: string): Element => {
  const leaf = leafIn(root, text)
  if (!leaf) throw new Error(`Текст «${text}» не найден`)
  return leaf
}

const labelByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const label = wrapper
    .findAll('label, span')
    .find((item) =>
      item.element.children.length === 0
      && normalize(item.text()) === text)
  if (!label) throw new Error(`Подпись «${text}» не найдена`)
  return label
}

const labelAndInput = (wrapper: VueWrapper, labelText: string): {
  label: DOMWrapper<Element>
  input: DOMWrapper<HTMLInputElement>
} => {
  const label = labelByText(wrapper, labelText)
  const id = label.attributes('for')
  if (!id) throw new Error(`Подпись «${labelText}» не связана с полем через for`)
  const input = wrapper.findAll<HTMLInputElement>('input').find((item) => item.attributes('id') === id)
  if (!input) throw new Error(`Поле для подписи «${labelText}» не найдено`)
  return { label, input }
}

const fieldByLabel = (wrapper: VueWrapper, labelText: string): DOMWrapper<Element> => {
  const label = labelByText(wrapper, labelText)
  let node: Element | null = label.element.parentElement
  while (node !== null && node.querySelector('[role="combobox"]') === null) {
    node = node.parentElement
  }
  if (node === null) throw new Error(`Поле «${labelText}» не найдено`)
  return new DOMWrapper(node)
}

const buttonByText = (wrapper: VueWrapper, text: string): DOMWrapper<HTMLButtonElement> => {
  const button = wrapper
    .findAll<HTMLButtonElement>('button')
    .find((item) => normalize(item.text()) === text)
  if (!button) throw new Error(`Кнопка «${text}» не найдена`)
  return button
}

const checkboxByLabel = (wrapper: VueWrapper, text: string): DOMWrapper<HTMLInputElement> => {
  const label = wrapper
    .findAll('label')
    .find((item) => normalize(item.text()).includes(text))
  const input = label?.find<HTMLInputElement>('input[type="checkbox"]')
  if (!input) throw new Error(`Флажок «${text}» не найден`)
  return input
}

const findById = (root: Element, id: string): Element | null => {
  if (root.id === id) return root
  return Array.from(root.querySelectorAll('[id]')).find((element) => element.id === id) ?? null
}

const accessibleName = (element: Element, wrapper: VueWrapper): string => {
  const labelledBy = element.getAttribute('aria-labelledby')
  if (labelledBy !== null) {
    return normalize(labelledBy
      .split(/\s+/)
      .map((id) => {
        const target = findById(wrapper.element, id)
        return target === null ? '' : target.textContent ?? ''
      })
      .join(' '))
  }
  return normalize(element.getAttribute('aria-label') ?? '')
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

const expectSubtitleStyle = (element: Element, rules: StyleRule[]): void => {
  const styles = styleFor(element, rules)
  const fontSize = styles.get('font-size') ?? ''
  expect(fontSize === 'var(--text-caption)' || resolveVars(fontSize).trim() === '12px').toBe(true)
  expect((styles.get('color') ?? '').includes('--login-text-muted')).toBe(true)
}

const commonAncestor = (first: Element, second: Element): Element => {
  let current: Element | null = first
  while (current !== null) {
    if (current.contains(second)) return current
    current = current.parentElement
  }
  throw new Error('Общий предок кнопок не найден')
}

const ancestorChain = (element: Element, stop: Element): Element[] => {
  const result: Element[] = []
  let current: Element | null = element
  while (current !== null && current !== stop) {
    result.push(current)
    current = current.parentElement
  }
  return result
}

const topBorderUsesSubtle = (styles: Map<string, string>): boolean =>
  ['border-top', 'border-block-start', 'box-shadow']
    .map((property) => styles.get(property) ?? '')
    .join(' ')
    .includes('--border-subtle')

const isRowLayout = (styles: Map<string, string>): boolean => {
  const display = styles.get('display') ?? ''
  const direction = styles.get('flex-direction') ?? 'row'
  return (display.includes('flex') || display.includes('grid')) && direction !== 'column' && direction !== 'column-reverse'
}

const expectFooter = (
  wrapper: VueWrapper,
  rules: StyleRule[],
  card: Element,
  backText: string,
  submitText: string,
): { back: DOMWrapper<HTMLButtonElement>; submit: DOMWrapper<HTMLButtonElement>; chain: Element[] } => {
  const back = buttonByText(wrapper, backText)
  const submit = buttonByText(wrapper, submitText)
  expect(back.classes()).toContain('btn-quiet')
  expect(submit.classes()).toContain('btn-primary')
  expect(submit.attributes('type')).toBe('submit')
  expect(back.element.compareDocumentPosition(submit.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  const common = commonAncestor(back.element, submit.element)
  const chain = ancestorChain(common, card)
  const footerLine = chain.some((element) => topBorderUsesSubtle(directStyle(element, rules)))
  const divider = Array.from(card.querySelectorAll('*')).some((element) => {
    const styles = directStyle(element, rules)
    const background = styles.get('background') ?? styles.get('background-color') ?? ''
    const height = resolveVars(styles.get('height') ?? '').trim()
    return height === '1px' && background.includes('--border-subtle')
  })
  expect(footerLine || divider).toBe(true)
  expect(chain.some((element) => isRowLayout(directStyle(element, rules)))).toBe(true)
  const aligned = chain.some((element) => {
    const justify = directStyle(element, rules).get('justify-content') ?? ''
    return justify.includes('space-between') || justify.includes('flex-end')
  })
    || (directStyle(submit.element, rules).get('margin-left') ?? '').includes('auto')
    || (directStyle(back.element, rules).get('margin-right') ?? '').includes('auto')
  expect(aligned).toBe(true)
  return { back, submit, chain }
}

const parsePx = (value: string | undefined): number | null => {
  if (value === undefined) return null
  const match = /^(-?\d+(?:\.\d+)?)px$/.exec(resolveVars(value).trim())
  return match?.[1] === undefined ? null : Number(match[1])
}

const horizontalPadding = (styles: Map<string, string>): number => {
  const left = parsePx(styles.get('padding-left'))
  const right = parsePx(styles.get('padding-right'))
  if (left !== null || right !== null) return (left ?? 0) + (right ?? 0)
  const shorthand = styles.get('padding') ?? styles.get('padding-inline') ?? ''
  const parts = resolveVars(shorthand).trim().split(/\s+/).filter((part) => part !== '')
  if (parts.length === 0) return 0
  const side = (part: string | undefined): number => {
    if (part === undefined) return 0
    const match = /^(-?\d+(?:\.\d+)?)px$/.exec(part)
    return match?.[1] === undefined ? 0 : Number(match[1])
  }
  if (parts.length === 1) return 2 * side(parts[0])
  if (parts.length === 2 || parts.length === 3) return 2 * side(parts[1])
  return side(parts[1]) + side(parts[3])
}

const serverProps = (overrides: Record<string, unknown> = {}): InstanceType<typeof ServerProfileForm>['$props'] =>
  ({
    form: { serverUrl: '' },
    isSubmitting: false,
    isValid: true,
    errorMessage: '',
    canGoBack: true,
    ...overrides,
  }) as InstanceType<typeof ServerProfileForm>['$props']

const offlineProps = (overrides: Record<string, unknown> = {}): InstanceType<typeof OfflineProfileForm>['$props'] =>
  ({
    form: {
      name: '',
      mcVersion: '1.20.1',
      modLoader: 'fabric',
      loaderVersion: '0.16.9',
      includeSnapshots: false,
    },
    mcVersionOptions: [{ title: '1.20.1', value: '1.20.1' }],
    loaderOptions: [
      { title: 'Без загрузчика (Vanilla)', value: 'vanilla' },
      { title: 'Fabric', value: 'fabric' },
      { title: 'Forge', value: 'forge' },
      { title: 'NeoForge', value: 'neoforge' },
    ],
    loaderVersionOptions: [{ title: '0.16.9', value: '0.16.9' }],
    needsLoaderVersion: true,
    isLoadingMcVersions: false,
    isLoadingLoaderVersions: false,
    mcVersionsError: '',
    loaderVersionsError: '',
    isSubmitting: false,
    isValid: true,
    errorMessage: '',
    canGoBack: true,
    ...overrides,
  }) as InstanceType<typeof OfflineProfileForm>['$props']

describe('ProfileFormShell', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(clearSession).mockReset().mockResolvedValue(undefined)
    vi.mocked(createOfflineProfile).mockReset()
    vi.mocked(createServerProfile).mockReset()
    vi.mocked(getLoaderVersions).mockReset().mockResolvedValue([])
    vi.mocked(getMinecraftVersions).mockReset().mockResolvedValue(['1.20.1'])
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('TC-2: renders the server profile card with title, subtitle, labelled address field and footer actions', () => {
    const wrapper = mount(ServerProfileForm, { props: serverProps() })
    const card = wrapper.get('[role="group"]')

    expect(accessibleName(card.element, wrapper)).toBe('Добавить сервер')
    const title = requireLeaf(card.element, 'Добавить сервер')
    expectTitleRole(title, shellRules)
    const subtitle = requireLeaf(
      card.element,
      'Введите адрес сервера: версия, сборка и моды загрузятся с него автоматически',
    )
    expectSubtitleStyle(subtitle, shellRules)

    const field = labelAndInput(wrapper, 'Адрес сервера')
    expect(card.element.contains(field.input.element)).toBe(true)
    expect(field.label.element.compareDocumentPosition(field.input.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    expectFooter(wrapper, shellRules, card.element, 'Назад', 'Добавить')

    wrapper.unmount()
  })

  it('TC-3: renders the offline profile card with all fields and footer actions', () => {
    const wrapper = mount(OfflineProfileForm, { props: offlineProps() })
    const card = wrapper.get('[role="group"]')

    expect(accessibleName(card.element, wrapper)).toBe('Одиночная игра')
    const title = requireLeaf(card.element, 'Одиночная игра')
    expectTitleRole(title, shellRules)
    const subtitle = requireLeaf(
      card.element,
      'Локальный профиль: сервер не используется, файлы не синхронизируются',
    )
    expectSubtitleStyle(subtitle, shellRules)

    const nameField = labelAndInput(wrapper, 'Название профиля')
    expect(fieldByLabel(wrapper, 'Версия Minecraft').find('[role="combobox"]').exists()).toBe(true)
    const versionLabel = labelByText(wrapper, 'Версия Minecraft')
    const loaderLabel = labelByText(wrapper, 'Загрузчик модов')
    const loaderVersionLabel = labelByText(wrapper, 'Версия загрузчика')
    for (const [label, text] of [
      [versionLabel, 'Версия Minecraft'],
      [loaderLabel, 'Загрузчик модов'],
      [loaderVersionLabel, 'Версия загрузчика'],
    ] as const) {
      const control = fieldByLabel(wrapper, text).find('[role="combobox"]')
      expect(control.exists()).toBe(true)
      expect(label.element.compareDocumentPosition(control.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    }

    const snapshotsLabel = wrapper
      .findAll('label')
      .find((item) => normalize(item.text()).includes('Показывать снапшоты'))
    expect(snapshotsLabel).toBeDefined()
    expect(snapshotsLabel!.find('input[type="checkbox"]').exists()).toBe(true)

    const ordered = [
      nameField.label.element,
      versionLabel.element,
      snapshotsLabel!.element,
      loaderLabel.element,
      loaderVersionLabel.element,
    ]
    for (let index = 0; index < ordered.length - 1; index += 1) {
      const current = ordered[index]!
      const next = ordered[index + 1]!
      expect(current.compareDocumentPosition(next) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    }

    expectFooter(wrapper, shellRules, card.element, 'Назад', 'Создать профиль')

    wrapper.unmount()
  })

  it('TC-18: shows version load errors through the dropdown hint and marks the field invalid', () => {
    const wrapper = mount(OfflineProfileForm, {
      props: offlineProps({
        mcVersionsError: 'Не удалось загрузить версии Minecraft',
        loaderVersionsError: 'Не удалось загрузить версии загрузчика',
      }),
    })

    const dropdowns = wrapper.findAll('.offline-profile .dropdown')
    const hints = wrapper.findAll('.offline-profile .dropdown__hint--error')
    const invalid = dropdowns.filter((dropdown) => dropdown.find('.dropdown__hint--error').exists())

    expect(hints.map((hint) => hint.text())).toEqual([
      'Не удалось загрузить версии Minecraft',
      'Не удалось загрузить версии загрузчика',
    ])
    invalid.forEach((dropdown, index) => {
      const control = dropdown.get('[role="combobox"]')
      const hint = hints[index]
      expect(control.attributes('aria-invalid')).toBe('true')
      expect(control.attributes('aria-describedby')).toBe(hint?.attributes('id'))
    })

    wrapper.unmount()
  })

  it('TC-5: disables Add for an empty server address and enables it after typing', async () => {
    const wrapper = mount(AddProfileTab, { props: { embedded: false } })
    const add = (): DOMWrapper<HTMLButtonElement> => buttonByText(wrapper, 'Добавить')
    const { input } = labelAndInput(wrapper, 'Адрес сервера')

    expect(add().attributes('disabled')).toBeDefined()
    await input.setValue('mc.example.com')
    await nextTick()
    expect(add().attributes('disabled')).toBeUndefined()
    await input.setValue('')
    await nextTick()
    expect(add().attributes('disabled')).toBeDefined()
    await input.setValue('   ')
    await nextTick()
    expect(add().attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('TC-6: disables Create profile for an empty name or missing version regardless of the other fields', async () => {
    const wrapper = mount(AddProfileTab, { props: { embedded: false } })
    const create = (): DOMWrapper<HTMLButtonElement> => buttonByText(wrapper, 'Создать профиль')
    const openOffline = async (): Promise<void> => {
      await wrapper.findAll('[role="tab"]')[1]!.trigger('click')
      await flushPromises()
    }

    await openOffline()
    expect(create().attributes('disabled')).toBeDefined()
    const snapshots = checkboxByLabel(wrapper, 'Показывать снапшоты')
    await snapshots.setValue(true)
    await flushPromises()
    expect(create().attributes('disabled')).toBeDefined()
    const { input: name } = labelAndInput(wrapper, 'Название профиля')
    await name.setValue('My profile')
    await nextTick()
    expect(create().attributes('disabled')).toBeUndefined()
    await snapshots.setValue(false)
    await flushPromises()
    expect(create().attributes('disabled')).toBeUndefined()
    await name.setValue('   ')
    await nextTick()
    expect(create().attributes('disabled')).toBeDefined()
    wrapper.unmount()

    vi.mocked(getMinecraftVersions).mockResolvedValue([])
    const emptyVersions = mount(AddProfileTab, { props: { embedded: false } })
    await emptyVersions.findAll('[role="tab"]')[1]!.trigger('click')
    await flushPromises()
    const emptyCreate = (): DOMWrapper<HTMLButtonElement> => buttonByText(emptyVersions, 'Создать профиль')
    const { input: emptyName } = labelAndInput(emptyVersions, 'Название профиля')
    await emptyName.setValue('My profile')
    await nextTick()
    expect(emptyCreate().attributes('disabled')).toBeDefined()
    emptyVersions.unmount()
  })

  it('TC-16: narrows the card to the sheet width minus the field, keeps fields inside and anchors the footer at the bottom', () => {
    const wrapper = mount(AddProfileTab, { props: { embedded: false } })
    const root = wrapper.get('.add-profile-tab')
    const card = wrapper.get('[role="group"]')
    const cardNodes = [card.element, ...Array.from(card.element.querySelectorAll('form'))]

    const rootStyles = directStyle(root.element, profileRules)
    const padding = rootStyles.get('padding') ?? ''
    expect(padding.includes('--page-padding-y') || resolveVars(padding).includes('28px')).toBe(true)
    expect(padding.includes('--page-padding-x') || resolveVars(padding).includes('28px')).toBe(true)

    const widthValues = cardNodes.flatMap((node) => [
      directStyle(node, profileRules).get('width') ?? '',
      directStyle(node, profileRules).get('max-width') ?? '',
    ])
    expect(widthValues.some((value) => value.includes('520') || resolveVars(value).includes('520'))).toBe(true)
    const fluid = cardNodes.some((node) => {
      const styles = directStyle(node, profileRules)
      const width = resolveVars(styles.get('width') ?? '').trim()
      const maxWidth = resolveVars(styles.get('max-width') ?? '').trim()
      if (width === '' || width === 'auto' || width.includes('%') || width.includes('min(') || width.includes('calc(')) return true
      return /^\d+(?:\.\d+)?px$/.test(width)
        && (maxWidth.includes('%') || maxWidth.includes('min(') || maxWidth.includes('calc('))
    })
    expect(fluid).toBe(true)

    const paddingHorizontal = cardNodes.reduce((sum, node) => sum + horizontalPadding(directStyle(node, profileRules)), 0)
    const innerCap = Array.from(card.element.querySelectorAll('*')).some((element) => {
      const maxWidth = resolveVars(directStyle(element, profileRules).get('max-width') ?? '').trim()
      const match = /^(\d+(?:\.\d+)?)px$/.exec(maxWidth)
      return match?.[1] !== undefined && Number(match[1]) > 0 && Number(match[1]) <= 472
    })
    expect(paddingHorizontal >= 48 || innerCap).toBe(true)

    const tooWide = Array.from(card.element.querySelectorAll('*')).flatMap((element) => {
      const styles = directStyle(element, profileRules)
      return ['width', 'min-width'].flatMap((property) => {
        const resolved = resolveVars(styles.get(property) ?? '').trim()
        const match = /^(\d+(?:\.\d+)?)px$/.exec(resolved)
        return match?.[1] !== undefined && Number(match[1]) > 472
          ? [`${element.tagName.toLowerCase()}:${property}=${resolved}`]
          : []
      })
    })
    expect(tooWide).toEqual([])

    const footer = expectFooter(wrapper, profileRules, card.element, 'Назад', 'Добавить')
    const flexColumn = cardNodes.some((node) => {
      const styles = directStyle(node, profileRules)
      return (styles.get('display') ?? '').includes('flex') && (styles.get('flex-direction') ?? 'row') === 'column'
    })
    expect(flexColumn).toBe(true)
    const anchored = footer.chain.some((element) => {
      const styles = directStyle(element, profileRules)
      return ['margin-top', 'margin-block-start'].some((property) => (styles.get(property) ?? '').trim() === 'auto')
    })
      || cardNodes.some((node) => (directStyle(node, profileRules).get('justify-content') ?? '') === 'space-between')
      || Array.from(card.element.querySelectorAll('*')).some((element) => {
        if (footer.chain.includes(element)) return false
        const styles = directStyle(element, profileRules)
        const flex = styles.get('flex') ?? ''
        return flex === '1' || flex.startsWith('1 ') || styles.get('flex-grow') === '1'
      })
    expect(anchored).toBe(true)

    wrapper.unmount()
  })
})
