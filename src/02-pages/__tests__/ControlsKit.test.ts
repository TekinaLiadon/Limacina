import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import { SegmentedControl, vFocus } from '@/06-shared'
import { useSettingsStore } from '@/05-entities'
import { stubMatchMedia } from '@/test-support/dom'
import ControlsKit from '../ControlsKit.vue'

const api = vi.hoisted(() => ({
  saveTheme: vi.fn(),
  setWindowBackgroundColor: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  saveTheme: api.saveTheme,
  setWindowBackgroundColor: api.setWindowBackgroundColor,
}))

const routerSource = readFileSync(join(process.cwd(), 'src/01-app/router.ts'), 'utf-8')

const layoutSources = [
  'src/01-app/App.vue',
  'src/01-app/AppLayout.vue',
  'src/03-widgets/spine/Spine.vue',
  'src/03-widgets/frame/BottomBar.vue',
].map((path) => ({ path, source: readFileSync(join(process.cwd(), path), 'utf-8') }))

const matchingClose = (source: string, openIndex: number): number => {
  const open = source[openIndex]
  if (open !== '{' && open !== '[' && open !== '(') return openIndex
  const pairs: Record<string, string> = { '{': '}', '[': ']', '(': ')' }
  const close = pairs[open] ?? ''
  let depth = 0
  for (let index = openIndex; index < source.length; index += 1) {
    const char = source[index]
    if (char === open) depth += 1
    if (char === close) {
      depth -= 1
      if (depth === 0) return index
    }
  }
  return source.length
}

const statementEnd = (source: string, start: number): number => {
  let depth = 0
  for (let index = start; index < source.length; index += 1) {
    const char = source[index]
    if (char === '(' || char === '[' || char === '{') depth += 1
    if (char === ')' || char === ']' || char === '}') {
      if (depth === 0) return index
      depth -= 1
    }
    if (depth === 0 && (char === '\n' || char === ';')) return index
  }
  return source.length
}

const skipSpace = (source: string, start: number): number => {
  let index = start
  while (index < source.length && /\s/.test(source[index] ?? '')) index += 1
  return index
}

const guardedSpanFrom = (source: string, devIndex: number): [number, number] => {
  const devEnd = devIndex + 'import.meta.env.DEV'.length
  const before = source.slice(0, devIndex).trimEnd()
  if (before.endsWith('!')) return [devIndex, devIndex]
  const next = skipSpace(source, devEnd)

  if (source[next] === '?') {
    const branch = skipSpace(source, next + 1)
    const char = source[branch]
    if (char === '[' || char === '{') return [branch, matchingClose(source, branch)]
    return [branch, statementEnd(source, branch)]
  }
  if (source.startsWith('&&', next)) {
    return [next, statementEnd(source, next + 2)]
  }

  if (/\bif\s*\($/.test(before) && source[next] === ')') {
    const bodyStart = skipSpace(source, next + 1)
    if (source[bodyStart] === '{') return [bodyStart, matchingClose(source, bodyStart)]
    return [bodyStart, statementEnd(source, bodyStart)]
  }

  return [devIndex, devIndex]
}

const guardedSpans = (source: string): [number, number][] => {
  const spans: [number, number][] = []
  const token = 'import.meta.env.DEV'
  let index = source.indexOf(token)
  while (index !== -1) {
    spans.push(guardedSpanFrom(source, index))
    index = source.indexOf(token, index + token.length)
  }
  return spans
}

const occurrencesOf = (source: string, token: string): number[] => {
  const indexes: number[] = []
  let index = source.indexOf(token)
  while (index !== -1) {
    indexes.push(index)
    index = source.indexOf(token, index + 1)
  }
  return indexes
}

const isGuarded = (source: string, index: number): boolean =>
  guardedSpans(source).some(([start, end]) => index > start && index < end)

const GROUPS: { name: string; pattern: RegExp }[] = [
  { name: 'кнопки', pattern: /кнопк/i },
  { name: 'строки навигации', pattern: /навигац/i },
  { name: 'поля', pattern: /пол[яе]/i },
  { name: 'списки', pattern: /списк|выпадающ/i },
  { name: 'флажки и сегменты', pattern: /флаж|сегмент|переключател/i },
  { name: 'значки, счётчик, точка, ползунок и прогресс', pattern: /значк|счётчик|счетчик|точк|ползун|прогресс/i },
  { name: 'карточки, меню, панель, заглушка и плашки', pattern: /карточк|меню|панел|заглушк|плашк/i },
  { name: 'подсказка, уведомление, окна и прелоадер', pattern: /подсказк|уведомлен|окн|подтвержден|прелоадер/i },
]

const STATES = ['покой', 'наведен', 'нажат', 'недоступ', 'загруз', 'фокус']

let pinia: Pinia
let wrapper: VueWrapper | null = null

const mountPage = (): VueWrapper => {
  wrapper = mount(ControlsKit, {
    attachTo: document.body,
    global: {
      plugins: [pinia],
      directives: { focus: vFocus },
    },
  })
  return wrapper
}

const themeButtons = (page: VueWrapper) =>
  page.findAll('button').filter((button) =>
    /тема|тёмн|темн|светл|режим/i.test(`${button.text()} ${button.attributes('aria-label') ?? ''}`),
  )

beforeEach((): void => {
  pinia = createPinia()
  setActivePinia(pinia)
  localStorage.clear()
  api.saveTheme.mockReset()
  api.saveTheme.mockResolvedValue({})
  api.setWindowBackgroundColor.mockReset()
  api.setWindowBackgroundColor.mockResolvedValue(undefined)
  stubMatchMedia()
})

afterEach((): void => {
  wrapper?.unmount()
  wrapper = null
  document.body.innerHTML = ''
  document.documentElement.removeAttribute('data-theme')
  localStorage.clear()
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('ControlsKit', () => {
  it('mounts with the controls-kit block and an h2 title', () => {
    const page = mountPage()

    expect(page.find('.controls-kit').exists()).toBe(true)
    expect(page.find('h2').exists()).toBe(true)
    expect(page.find('h2').text()).not.toBe('')
  })

  it('renders a titled section for every control and mixin group of files 199-206', () => {
    const page = mountPage()
    const headings = page.findAll('h2, h3, h4').map((heading) => heading.text())

    for (const group of GROUPS) {
      expect(headings.some((heading) => group.pattern.test(heading)), group.name).toBe(true)
    }
  })

  it('shows every sheet 02 state caption and the three button heights', () => {
    const page = mountPage()
    const text = page.text().toLowerCase()

    for (const state of STATES) {
      expect(text, state).toContain(state)
    }
    expect(page.find('.btn-sm').exists()).toBe(true)
    expect(page.find('.btn-lg').exists()).toBe(true)
  })

  it('renders the shared controls of the groups', () => {
    const page = mountPage()

    for (const selector of [
      '.btn-primary',
      '.btn-secondary',
      '.btn-quiet',
      '.btn-danger',
      '.nav-row',
      '.input__text',
      '.select-base',
      '.checkbox__box',
      '.progress-bar',
      '.segmented',
      '.skeleton',
      '.tooltip',
      '.preloader',
    ]) {
      expect(page.find(selector).exists(), selector).toBe(true)
    }
    expect(page.findAll('.select-base').length).toBeGreaterThan(1)
  })

  it('shows the segmented control in its pressed, tab and icon looks', () => {
    const page = mountPage()
    const controls = page.findAllComponents(SegmentedControl)

    expect(controls.length).toBeGreaterThanOrEqual(4)
    expect(page.find('.segmented--icons').exists()).toBe(true)
    expect(page.find('.segmented--stretch').exists()).toBe(true)
    expect(page.find('.segmented__count').text()).toBe('12')
    expect(page.findAll('[role="tab"]').length).toBe(2)
    expect(page.findAll('.segmented__item').some((item) => item.text() === 'Авто' && item.attributes('disabled') !== undefined)).toBe(true)
    expect(page.find('.nav-row__badge').text()).toBe('3')
    expect(page.find('.skeleton--list-item').exists()).toBe(true)
  })

  it('renders the three slider tracks and the ProgressBar values with and without a label', () => {
    const page = mountPage()
    const progressValues = page
      .findAll('[role="progressbar"]')
      .map((bar) => bar.attributes('aria-valuenow'))

    expect(page.findAll('input[type="range"]').length).toBe(3)
    expect(page.find('.controls-kit__slider__fill--dual').exists()).toBe(true)
    expect(progressValues).toEqual(['65', '0', '100'])
    expect(page.findAll('.progress-bar__label').length).toBe(2)
  })

  it('shows the disabled, loading and locked variants', () => {
    const page = mountPage()

    expect(page.findAll('[disabled]').length).toBeGreaterThan(0)
    expect(page.findAll('[aria-busy="true"]').length).toBeGreaterThan(0)
    expect(page.findAll('[aria-disabled="true"]').length).toBeGreaterThan(0)
  })

  it('switches between the dark and the light mode from the page', async () => {
    vi.useFakeTimers()
    const page = mountPage()
    const buttons = themeButtons(page)
    const observed = new Set<string>([document.documentElement.getAttribute('data-theme') ?? ''])

    expect(buttons.length).toBeGreaterThan(0)

    for (const button of buttons) {
      await button.trigger('click')
      await nextTick()
      await vi.advanceTimersByTimeAsync(1500)
      observed.add(document.documentElement.getAttribute('data-theme') ?? '')
    }

    expect(observed).toEqual(new Set(['default-dark', 'default-light']))
  })

  it('previews both modes without writing the theme to the store or the config', async () => {
    const page = mountPage()
    const settings = useSettingsStore()
    const initialTheme = settings.theme

    for (const button of themeButtons(page)) {
      await button.trigger('click')
      await nextTick()
    }

    expect(settings.theme).toBe(initialTheme)
    expect(api.saveTheme).not.toHaveBeenCalled()
    expect(localStorage.getItem('limacina-theme')).toBeNull()
  })

  it('renders every group in the light mode without console errors', async () => {
    vi.useFakeTimers()
    const errorSpy = vi.spyOn(console, 'error').mockImplementation((): void => {})
    const page = mountPage()
    const lightButton = themeButtons(page).find((button) =>
      /светл/i.test(`${button.text()} ${button.attributes('aria-label') ?? ''}`),
    )

    expect(lightButton).toBeDefined()
    await lightButton?.trigger('click')
    await nextTick()
    await vi.advanceTimersByTimeAsync(1500)

    expect(document.documentElement.getAttribute('data-theme')).toBe('default-light')
    const headings = page.findAll('h2, h3, h4').map((heading) => heading.text())
    for (const group of GROUPS) {
      expect(headings.some((heading) => group.pattern.test(heading)), group.name).toBe(true)
    }
    expect(errorSpy).not.toHaveBeenCalled()
  })

  it('mounts and switches the theme without console errors', async () => {
    const errorSpy = vi.spyOn(console, 'error').mockImplementation((): void => {})
    const page = mountPage()

    const [button] = themeButtons(page)
    expect(button).toBeDefined()
    await button?.trigger('click')
    await nextTick()

    expect(errorSpy).not.toHaveBeenCalled()
  })
})

describe('ControlsKit route', () => {
  it('declares /controls-kit with the lazy ControlsKit page', () => {
    expect(routerSource).toContain('/controls-kit')
    expect(routerSource).toMatch(/import\(\s*['"]@\/02-pages\/ControlsKit\.vue['"]\s*\)/)
  })

  it('keeps every ControlsKit reference in router.ts behind import.meta.env.DEV', () => {
    const indexes = [
      ...occurrencesOf(routerSource, 'controls-kit'),
      ...occurrencesOf(routerSource, 'ControlsKit'),
    ]

    expect(indexes.length).toBeGreaterThan(0)
    expect(guardedSpans(routerSource).length).toBeGreaterThan(0)
    for (const index of indexes) {
      const around = routerSource.slice(Math.max(0, index - 60), index + 60)
      expect(isGuarded(routerSource, index), around).toBe(true)
    }
  })

  it('adds no link to the showcase in the navigation, header or sidebar', () => {
    for (const { path, source } of layoutSources) {
      expect(source, path).not.toContain('controls-kit')
      expect(source, path).not.toContain('ControlsKit')
    }
  })
})
