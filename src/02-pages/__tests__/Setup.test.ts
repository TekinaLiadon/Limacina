import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import Setup from '../Setup.vue'
import { AddProfileTab } from '@/03-widgets'
import {
  createServerProfile,
  initializeLauncher,
} from '@/06-shared/api'
import { useCoreStore } from '@/05-entities'
import { stubMatchMedia } from '@/test-support/dom'
import { makeLauncherConfig, makeProjectConfig } from '@/test-support/fixtures'

const api = vi.hoisted(() => ({
  clearSession: vi.fn(),
  createServerProfile: vi.fn(),
  initializeLauncher: vi.fn(),
  saveAnimationsEnabled: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  initializeLauncher: api.initializeLauncher,
  saveAnimationsEnabled: api.saveAnimationsEnabled,
  createServerProfile: api.createServerProfile,
  clearSession: api.clearSession,
}))

const router = vi.hoisted(() => ({
  push: vi.fn(),
  replace: vi.fn(),
  currentRoute: { name: 'Setup' },
}))

vi.mock('vue-router', () => ({
  useRouter: (): { push: typeof router.push; replace: typeof router.replace } => router,
  useRoute: (): { name: string } => router.currentRoute,
}))

interface StyleRule {
  selector: string
  declarations: Map<string, string>
  media: string
}

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenMap = new Map<string, string>()
for (const match of colorsSource.matchAll(/(--[\w-]+):\s*([^;]+);/g)) {
  const [, name, value] = match
  if (name !== undefined && value !== undefined) tokenMap.set(name, value.trim())
}

const resolveVars = (value: string): string => {
  let result = value
  for (let pass = 0; pass < 8; pass += 1) {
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

const mediaMatches = (media: string, width: number): boolean => {
  if (media === '') return true
  const conditions = media.replace(/^@media\s*/, '').split(/\s+and\s+/)
  return conditions.every((condition) => {
    const trimmed = condition.trim().replace(/^\(/, '').replace(/\)$/, '')
    const maxMatch = trimmed.match(/width\s*<=\s*(\d+)px/) ?? trimmed.match(/max-width:\s*(\d+)px/)
    if (maxMatch?.[1] !== undefined) return width <= Number(maxMatch[1])
    const lessMatch = trimmed.match(/width\s*<\s*(\d+)px/)
    if (lessMatch?.[1] !== undefined) return width < Number(lessMatch[1])
    const minMatch = trimmed.match(/width\s*>=\s*(\d+)px/) ?? trimmed.match(/min-width:\s*(\d+)px/)
    if (minMatch?.[1] !== undefined) return width >= Number(minMatch[1])
    const moreMatch = trimmed.match(/width\s*>\s*(\d+)px/)
    if (moreMatch?.[1] !== undefined) return width > Number(moreMatch[1])
    return false
  })
}

const parseRules = (css: string): StyleRule[] => {
  const rules: StyleRule[] = []
  let index = 0
  const skipWhitespace = (): void => {
    while (index < css.length && /\s/.test(css[index] ?? '')) index += 1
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
  const parseBlock = (stopAtClosingBrace: boolean, media: string): void => {
    while (index < css.length) {
      skipWhitespace()
      if (index >= css.length) break
      if (css[index] === '}') {
        index += 1
        if (stopAtClosingBrace) return
        continue
      }
      const headStart = index
      while (index < css.length && css[index] !== '{' && css[index] !== '}') index += 1
      const head = css.slice(headStart, index).replace(/\s+/g, ' ').trim()
      if (css[index] !== '{') {
        if (css[index] === '}') {
          index += 1
          if (stopAtClosingBrace) return
        } else {
          index += 1
        }
        continue
      }
      index += 1
      if (head.startsWith('@')) {
        if (head.startsWith('@media')) {
          parseBlock(true, `${media} and ${head}`.replace(/^ and /, ''))
          continue
        }
        skipBlock()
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
      rules.push({ selector: head, declarations: parseDeclarations(body), media })
    }
  }
  parseBlock(false, '')
  return rules
}

const compileSfcRules = (relativePath: string): StyleRule[] => {
  const source = readFileSync(join(process.cwd(), relativePath), 'utf-8')
  const styleStart = source.indexOf('<style')
  const styleEnd = source.indexOf('</style>')
  if (styleStart < 0 || styleEnd < 0) return []
  const openEnd = source.indexOf('>', styleStart)
  const scss = source.slice(openEnd + 1, styleEnd).replace(/@\//g, 'src/')
  const { css } = compileString(scss, { loadPaths: [process.cwd()] })
  return parseRules(css)
}

const styleRules = [
  ...compileSfcRules('src/06-shared/components/Button.vue'),
  ...compileSfcRules('src/06-shared/components/Input.vue'),
  ...compileSfcRules('src/02-pages/Setup.vue'),
  ...compileSfcRules('src/03-widgets/tabs/SetupPathStep.vue'),
]

const directStyle = (element: Element, rules: StyleRule[], width: number): Map<string, string> => {
  const result = new Map<string, string>()
  for (const rule of rules) {
    if (!mediaMatches(rule.media, width)) continue
    if (rule.selector.includes(':')) continue
    const selectors = rule.selector.split(',').map((part) => part.trim())
    const matches = selectors.some((selector) => {
      if (selector === '' || selector.startsWith('@')) return false
      try {
        return element.matches(selector)
      } catch {
        return false
      }
    })
    if (!matches) continue
    for (const [property, value] of rule.declarations) result.set(property, value)
  }
  return result
}

const chainOf = (element: Element): Element[] => {
  const chain: Element[] = []
  let current: Element | null = element
  while (current !== null && current.tagName !== 'BODY' && current.tagName !== 'HTML') {
    chain.unshift(current)
    current = current.parentElement
  }
  return chain
}

const styleFor = (element: Element, width: number): Map<string, string> => {
  const result = new Map<string, string>()
  for (const node of chainOf(element)) {
    for (const [property, value] of directStyle(node, styleRules, width)) result.set(property, value)
  }
  return result
}

const pxNumber = (value: string | undefined): number | null => {
  if (!value) return null
  const resolved = resolveVars(value).trim()
  const match = resolved.match(/(\d+(?:\.\d+)?)px/)
  if (match?.[1] !== undefined) return Number(match[1])
  if (resolved === '0') return 0
  return null
}

const paddingSides = (styles: Map<string, string>): Record<'top' | 'right' | 'bottom' | 'left', number | null> => {
  const shorthand = styles.get('padding')
  const resolvedParts = shorthand ? resolveVars(shorthand).split(/\s+/).filter(Boolean) : []
  const fromShorthand = (side: 'top' | 'right' | 'bottom' | 'left'): number | null => {
    if (resolvedParts.length === 0) return null
    if (resolvedParts.length === 1) return pxNumber(resolvedParts[0])
    if (resolvedParts.length === 2) return pxNumber(side === 'top' || side === 'bottom' ? resolvedParts[0] : resolvedParts[1])
    if (resolvedParts.length === 3) {
      if (side === 'top') return pxNumber(resolvedParts[0])
      if (side === 'bottom') return pxNumber(resolvedParts[2])
      return pxNumber(resolvedParts[1])
    }
    const index: Record<'top' | 'right' | 'bottom' | 'left', number> = { top: 0, right: 1, bottom: 2, left: 3 }
    return pxNumber(resolvedParts[index[side]])
  }
  return {
    top: pxNumber(styles.get('padding-top')) ?? fromShorthand('top'),
    right: pxNumber(styles.get('padding-right')) ?? fromShorthand('right'),
    bottom: pxNumber(styles.get('padding-bottom')) ?? fromShorthand('bottom'),
    left: pxNumber(styles.get('padding-left')) ?? fromShorthand('left'),
  }
}

const lowestCommonAncestor = (first: Element, second: Element): Element | null => {
  const ancestors = new Set<Element>()
  let node: Element | null = first
  while (node !== null) {
    ancestors.add(node)
    node = node.parentElement
  }
  let current: Element | null = second
  while (current !== null) {
    if (ancestors.has(current)) return current
    current = current.parentElement
  }
  return null
}

const precedes = (first: Element, second: Element): boolean =>
  (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0

const leafByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper.findAll('*').find((item) =>
    item.element.children.length === 0
    && normalize(item.text()) === text
    && item.element.tagName !== 'SCRIPT'
    && item.element.tagName !== 'STYLE')

const buttonByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const match = wrapper.findAll('button').find((button) => normalize(button.text()) === text)
  if (!match) throw new Error(`Кнопка «${text}» не найдена`)
  return match
}

const inputByLabel = (wrapper: VueWrapper, labelText: string): DOMWrapper<HTMLInputElement> => {
  const label = wrapper.findAll('label').find((item) => normalize(item.text()) === labelText)
  const id = label?.attributes('for')
  if (!id) throw new Error(`Подпись поля «${labelText}» не найдена`)
  const input = wrapper.findAll<HTMLInputElement>('input').find((item) => item.attributes('id') === id)
  if (!input) throw new Error(`Поле «${labelText}» не найдено`)
  return input
}

const stepItems = (wrapper: VueWrapper): DOMWrapper<Element>[] => {
  const list = wrapper.find('ol, ul, [role="list"]')
  if (!list.exists()) throw new Error('Список шагов не найден')
  return list.findAll('li, [role="listitem"]')
}

let pinia: Pinia

const mountSetup = (): VueWrapper => mount(Setup, { global: { plugins: [pinia] } })

beforeEach((): void => {
  pinia = createPinia()
  setActivePinia(pinia)
  vi.spyOn(console, 'error').mockImplementation(() => {})
  stubMatchMedia()
  api.initializeLauncher.mockReset()
  api.saveAnimationsEnabled.mockReset()
  api.createServerProfile.mockReset()
  api.clearSession.mockReset()
  api.clearSession.mockResolvedValue(undefined)
  api.saveAnimationsEnabled.mockResolvedValue(makeLauncherConfig({ launcherPath: '/games/Limacina' }))
  router.push.mockReset()
  router.replace.mockReset()
  router.currentRoute.name = 'Setup'
  const core = useCoreStore()
  core.offlineBuild = true
  core.defaultParentPath = '/games'
  core.launcherName = 'Limacina'
})

afterEach((): void => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('Setup', () => {
  it('TC-1: shows the first-run step list without navigation chrome and marks the folder step active', () => {
    const wrapper = mountSetup()

    expect(wrapper.find('.setup-screen').exists()).toBe(true)
    expect(wrapper.find('.setup-path-step').exists()).toBe(true)
    expect(wrapper.find('.spine').exists()).toBe(false)
    expect(wrapper.find('.bottom-bar').exists()).toBe(false)
    expect(wrapper.find('.titlebar').exists()).toBe(false)
    expect(wrapper.find('nav').exists()).toBe(false)

    const items = stepItems(wrapper)
    expect(items).toHaveLength(2)
    expect(normalize(items[0]?.text() ?? '')).toBe('Папка установки')
    expect(normalize(items[1]?.text() ?? '')).toBe('Добавить профиль')
    expect(items[0]?.attributes('aria-current') ?? '').not.toBe('')
    expect(items[1]?.attributes('aria-current')).toBeUndefined()

    const first = items[0]?.element
    const second = items[1]?.element
    const arrows = wrapper.findAll('[class*="arrow"], svg, [aria-hidden="true"]').filter((item) => {
      if (item.element.closest('.setup-path-step') !== null) return false
      if (/arrow/i.test(item.attributes('class') ?? '')) return true
      if (item.element.tagName.toLowerCase() === 'svg') return true
      return /->|→|➜|➝|⟶/.test(item.text())
    })
    const arrow = arrows.find((item) =>
      first !== undefined && second !== undefined
      && precedes(first, item.element)
      && precedes(item.element, second))
    expect(arrow).toBeDefined()

    wrapper.unmount()
  })

  it('TC-2: renders the 480 card with the mockup copy, readonly path field, install path panel and 48 high save', () => {
    const wrapper = mountSetup()
    const step = wrapper.get('.setup-path-step')
    const card = step.element.parentElement ?? step.element

    const eyebrow = leafByText(wrapper, 'Первый запуск')
    const title = wrapper.get('h1')
    const description = leafByText(wrapper, 'Укажите папку для хранения файлов лаунчера')
    expect(eyebrow).toBeDefined()
    expect(normalize(title.text())).toBe('Настройка лаунчера')
    expect(description).toBeDefined()
    expect(precedes(eyebrow!.element, title.element)).toBe(true)
    expect(precedes(title.element, description!.element)).toBe(true)

    const input = wrapper.get('input')
    expect(input.attributes('readonly')).toBeDefined()
    expect((input.element as HTMLInputElement).value).toBe('/games')
    const inputId = input.attributes('id')
    const linkedLabel = wrapper.findAll('label').find((label) => label.attributes('for') === inputId)
    expect(linkedLabel).toBeDefined()
    expect(normalize(linkedLabel?.text() ?? '')).not.toBe('')

    const browse = buttonByText(wrapper, 'Обзор')
    const save = buttonByText(wrapper, 'Сохранить')
    expect(precedes(input.element, browse.element)).toBe(true)
    const fieldRow = lowestCommonAncestor(input.element, browse.element)
    expect(fieldRow).not.toBeNull()
    expect(fieldRow?.contains(save.element)).toBe(false)
    const rowStyles = styleFor(fieldRow!, 960)
    expect(rowStyles.get('display') ?? '').toMatch(/flex|grid/)
    if ((rowStyles.get('display') ?? '').includes('flex')) {
      expect(rowStyles.get('flex-direction') ?? 'row').not.toContain('column')
    }

    const panelLabel = wrapper.findAll('*').find((item) =>
      item.element.children.length === 0
      && normalize(item.text()) === 'Путь установки'
      && item.element.tagName !== 'LABEL')
    expect(panelLabel).toBeDefined()
    expect(normalize(wrapper.text())).toContain('/games/Limacina')

    const cardStyles = styleFor(card, 960)
    const sizeText = `${resolveVars(cardStyles.get('max-width') ?? '')} ${resolveVars(cardStyles.get('width') ?? '')}`
    expect(sizeText).toContain('480')
    const cardAncestors = chainOf(card)
    const centered = cardAncestors.some((node) => {
      const styles = directStyle(node, styleRules, 960)
      const display = styles.get('display') ?? ''
      const place = styles.get('place-items') ?? ''
      if (display.includes('grid') && place.includes('center')) return true
      if (!display.includes('flex')) return false
      return (styles.get('justify-content') ?? '').includes('center') && (styles.get('align-items') ?? '').includes('center')
    })
    expect(centered).toBe(true)
    const contentPadding = paddingSides(styleFor(step.element, 960))
    expect(contentPadding.top).toBe(32)
    expect(contentPadding.right).toBe(32)
    expect(contentPadding.left).toBe(32)

    const saveStyles = styleFor(save.element, 960)
    expect(pxNumber(saveStyles.get('height')) ?? pxNumber(saveStyles.get('min-height'))).toBe(48)
    const saveWidth = resolveVars(saveStyles.get('width') ?? '')
    expect(saveWidth.includes('100%') || (saveStyles.get('align-self') ?? '') === 'stretch').toBe(true)

    wrapper.unmount()
  })

  it('TC-9: opens the profile step with the embedded profile form after the folder is saved', async () => {
    vi.mocked(initializeLauncher).mockResolvedValue(
      makeLauncherConfig({ launcherPath: '/games/Limacina', projectNames: [], currentProject: null }),
    )
    const wrapper = mountSetup()

    await buttonByText(wrapper, 'Сохранить').trigger('click')
    await flushPromises()

    expect(wrapper.find('.setup-path-step').exists()).toBe(false)
    const items = stepItems(wrapper)
    expect(items).toHaveLength(2)
    expect(items[0]?.attributes('aria-current')).toBeUndefined()
    expect(items[1]?.attributes('aria-current') ?? '').not.toBe('')
    expect(normalize(items[1]?.text() ?? '')).toBe('Добавить профиль')

    const profile = wrapper.findComponent(AddProfileTab)
    expect(profile.exists()).toBe(true)
    expect(profile.props('embedded')).toBe(true)
    expect(wrapper.find('.add-profile-tab--embedded').exists()).toBe(true)
    expect(normalize(wrapper.get('.add-profile-tab__eyebrow').text())).toBe('Первый запуск')
    expect(normalize(wrapper.get('h1').text())).toBe('Добавить профиль')

    wrapper.unmount()
  })

  it('TC-10: opens the home screen after a profile is added on the second step', async () => {
    useCoreStore().setLauncherConfig(makeLauncherConfig({ launcherPath: '/games/Limacina', projectNames: [], currentProject: null }))
    vi.mocked(createServerProfile).mockResolvedValue(
      makeProjectConfig({ projectName: 'example', online: true }),
    )
    const wrapper = mountSetup()

    await inputByLabel(wrapper, 'Адрес сервера').setValue('mc.example.com')
    await wrapper.get('form').trigger('submit')
    await flushPromises()

    expect(createServerProfile).toHaveBeenCalledWith('mc.example.com')
    expect(router.push).toHaveBeenCalledWith({ name: 'Accounts' })

    wrapper.unmount()
  })

  it('TC-16: keeps the card fluid down to the narrow sheet and the path field and browse button in one row', () => {
    const wrapper = mountSetup()
    const step = wrapper.get('.setup-path-step')
    const card = step.element.parentElement ?? step.element
    const cardStyles = styleFor(card, 520)
    const widthValue = resolveVars(cardStyles.get('width') ?? '')
    const maxWidthValue = resolveVars(cardStyles.get('max-width') ?? '')
    const combined = `${widthValue} ${maxWidthValue}`

    expect(combined).toContain('480')
    expect(/%|calc\(|min\(|clamp\(/.test(combined)).toBe(true)

    const screen = wrapper.element
    const screenStyles = directStyle(screen, styleRules, 520)
    const rootPadding = paddingSides(screenStyles)
    const pageGap = (rootPadding.left === 24 && rootPadding.right === 24) || /48|24px|24 /.test(combined)
    expect(pageGap).toBe(true)

    const input = wrapper.get('input')
    const browse = buttonByText(wrapper, 'Обзор')
    const save = buttonByText(wrapper, 'Сохранить')
    const fieldRow = lowestCommonAncestor(input.element, browse.element)
    expect(fieldRow).not.toBeNull()
    expect(fieldRow?.contains(save.element)).toBe(false)
    const rowStyles = styleFor(fieldRow!, 520)
    const display = rowStyles.get('display') ?? ''
    expect(display).toMatch(/flex|grid/)
    if (display.includes('flex')) {
      expect(rowStyles.get('flex-direction') ?? 'row').not.toContain('column')
      expect(rowStyles.get('flex-wrap') ?? 'nowrap').not.toBe('wrap')
    }

    let inputHost: Element | null = input.element
    while (inputHost !== null && inputHost.parentElement !== fieldRow) inputHost = inputHost.parentElement
    expect(inputHost).not.toBeNull()
    const inputStyles = styleFor(inputHost!, 520)
    const minWidth = resolveVars(inputStyles.get('min-width') ?? '').trim()
    const flex = resolveVars(inputStyles.get('flex') ?? '').trim()
    const shrinkable = minWidth === '0' || minWidth === '0px' || /\b0\b/.test(flex) || /\b0px\b/.test(flex)
    if (display.includes('flex')) {
      expect(shrinkable).toBe(true)
    }
    if (display.includes('grid')) {
      const columns = rowStyles.get('grid-template-columns') ?? ''
      expect(columns.includes('minmax(0') || shrinkable).toBe(true)
    }

    const browseStyles = styleFor(browse.element, 520)
    const browseWidth = [
      resolveVars(browseStyles.get('width') ?? ''),
      resolveVars(browseStyles.get('min-width') ?? ''),
      resolveVars(browseStyles.get('flex') ?? ''),
      resolveVars(browseStyles.get('flex-basis') ?? ''),
    ].join(' ')
    expect(browseWidth).toContain('84')

    wrapper.unmount()
  })

  it('hides the wizard progress when the launcher folder is already chosen', () => {
    useCoreStore().offlineBuild = false
    const wrapper = mountSetup()

    expect(wrapper.find('ol, ul, [role="list"]').exists()).toBe(false)

    wrapper.unmount()
  })
})
