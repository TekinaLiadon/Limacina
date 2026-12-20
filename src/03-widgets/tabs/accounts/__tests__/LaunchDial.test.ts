import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import type { StepProgressItem } from '@/06-shared'
import LaunchDial from '../LaunchDial.vue'

interface DialState {
  fraction: number
  percent: number
  total: number
  done: number
  countLabel: string
  title: string
  isLaunchingGame: boolean
  currentId: string
  currentLabel: string
  currentProgress: string
  logLine: string
  steps: StepProgressItem[]
}

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match?.[1]) throw new Error(`Токен ${name} не найден в colors.scss`)
  return match[1].trim()
}

const compiledStyle = (): string => {
  const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/LaunchDial.vue'), 'utf-8')
  const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
  const scss = style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/')
  return compileString(scss, { loadPaths: [process.cwd()] }).css
}

const stepItem = (
  number: number,
  status: StepProgressItem['status'],
  extra: Partial<StepProgressItem> = {},
): StepProgressItem => ({
  key: `step-${String(number).padStart(2, '0')}`,
  label: `Шаг ${String(number).padStart(2, '0')}`,
  status,
  skipped: false,
  untracked: false,
  current: 0,
  total: 0,
  detail: '',
  error: '',
  shownAt: 0,
  ...extra,
})

const plan = (total: number, done: number, active: number | null): StepProgressItem[] =>
  Array.from({ length: total }, (_, index) => {
    const number = index + 1
    if (number <= done) return stepItem(number, 'done')
    if (number === active) return stepItem(number, 'active', { current: 6, total: 10 })
    return stepItem(number, 'pending')
  })

const dialState = (overrides: Partial<DialState> = {}): DialState => ({
  fraction: 0.46,
  percent: 46,
  total: 10,
  done: 4,
  countLabel: '4 из 10',
  title: 'Подготовка запуска',
  isLaunchingGame: false,
  currentId: 'step-05',
  currentLabel: 'Шаг 05',
  currentProgress: '6 из 10',
  logLine: 'Скачивание библиотек',
  steps: plan(10, 4, 5),
  ...overrides,
})

const mountDial = (overrides: Partial<DialState> = {}) =>
  mount(LaunchDial, { props: { state: dialState(overrides) } })

describe('LaunchDial', () => {
  it('TC-1: fills the completed steps, rings the current node and leaves the rest on the track', () => {
    const wrapper = mountDial()

    const nodes = wrapper.findAll('.launch-dial__node')
    expect(nodes).toHaveLength(10)
    for (const node of nodes.slice(0, 4)) expect(node.classes()).toContain('launch-dial__node--done')
    expect(nodes[4]?.classes()).toContain('launch-dial__node--current')
    for (const node of nodes.slice(5)) expect(node.classes()).toContain('launch-dial__node--pending')

    wrapper.unmount()
  })

  it('TC-1: fills the arc to the model fraction, so the fill does not overtake the current node', () => {
    const wrapper = mountDial()

    const fill = wrapper.get('.launch-dial__fill').element as HTMLElement
    const fraction = Number(fill.style.getPropertyValue('--launch-dial-fraction'))
    expect(fraction).toBe(0.46)
    expect(fraction).toBeLessThan(5 / 10)

    wrapper.unmount()
  })

  it('TC-1: places nodes on step starts so the arc reaches the current node instead of lighting it early', () => {
    const wrapper = mountDial()

    const nodes = wrapper.findAll('.launch-dial__node')
    const indices = nodes.map((node) => Number((node.element as HTMLElement).style.getPropertyValue('--node-index')))
    expect(indices).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9])

    const fraction = Number((wrapper.get('.launch-dial__fill').element as HTMLElement).style.getPropertyValue('--launch-dial-fraction'))
    const currentIndex = nodes.findIndex((node) => node.classes().includes('launch-dial__node--current'))
    expect(currentIndex).toBe(4)
    expect(currentIndex / 10).toBeLessThan(fraction)

    wrapper.unmount()
  })

  it('TC-1: draws the 108 dial with the 8 ring and 12 nodes from the launch tokens', () => {
    expect(tokenValue('--launch-dial-size')).toBe('108px')
    expect(tokenValue('--launch-dial-thickness')).toBe('8px')
    expect(tokenValue('--launch-dial-node-size')).toBe('12px')

    const css = compiledStyle()
    expect(css).toContain('var(--launch-dial-size)')
    expect(css).toContain('var(--launch-dial-thickness)')
    expect(css).toContain('var(--launch-dial-node-size)')
  })

  it('draws the arc with a smooth SVG circle and shared RingDot states', () => {
    const wrapper = mountDial()

    const fill = wrapper.get('.launch-dial__fill')
    expect(fill.element.tagName.toLowerCase()).toBe('circle')
    expect(fill.element.getAttribute('pathLength') ?? fill.element.getAttribute('pathlength')).toBe('100')
    expect(fill.attributes('style')).toContain('stroke-dasharray: 46 100')

    const nodes = wrapper.findAll('.launch-dial__node')
    for (const node of nodes.slice(0, 4)) expect(node.get('.ring-dot').classes()).toContain('ring-dot--lit')
    expect(nodes[4]?.get('.ring-dot').classes()).toContain('ring-dot--checking')
    for (const node of nodes.slice(5)) expect(node.get('.ring-dot').classes()).toContain('ring-dot--pending')

    const css = compiledStyle()
    expect(css).toContain('stroke-width: var(--launch-dial-thickness)')
    expect(css).toContain('r: calc((var(--launch-dial-size) - var(--launch-dial-thickness)) / 2)')
    wrapper.unmount()
  })

  it('TC-2: shows 46% and 4 из 10 in the center for four done steps and the fifth at 60 percent', () => {
    const wrapper = mountDial()

    expect(wrapper.get('.launch-dial__percent').text()).toBe('46%')
    expect(wrapper.get('.launch-dial__count').text()).toBe('4 из 10')

    const css = compiledStyle()
    const percent = css.slice(css.indexOf('.launch-dial__percent {'), css.indexOf('.launch-dial__count'))
    expect(percent).toContain('var(--font-display)')

    wrapper.unmount()
  })

  it('TC-22: draws as many nodes as the plan has steps for the five-step online and three-step offline plans', () => {
    const online = mountDial({ total: 5, done: 2, countLabel: '2 из 5', currentId: 'step-03', steps: plan(5, 2, 3) })
    expect(online.findAll('.launch-dial__node')).toHaveLength(5)
    online.unmount()

    const offline = mountDial({ total: 3, done: 0, countLabel: '0 из 3', currentId: 'step-01', steps: plan(3, 0, 1) })
    expect(offline.findAll('.launch-dial__node')).toHaveLength(3)
    offline.unmount()
  })
})
