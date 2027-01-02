import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Icon from '../Icon.vue'
import Check from '../svg/Check.vue'
import Cross from '../svg/Cross.vue'
import type { IconType } from '@/06-shared/types'

const iconSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Icon.vue'), 'utf-8')
const generalSource = readFileSync(join(process.cwd(), 'src/01-app/assets/general.scss'), 'utf-8')

const iconRule = (): string => {
  const start = generalSource.indexOf('.icon {')
  if (start === -1) return ''
  const end = generalSource.indexOf('\n}\n', start)
  return generalSource.slice(start, end)
}

const ICON_TYPES: IconType[] = ['home', 'referrals', 'settings', 'puzzle', 'chevron-down', 'arrow-right', 'console']

describe('Icon', () => {
  it.each(ICON_TYPES)('renders the %s svg with the icon envelope', (type) => {
    const wrapper = mount(Icon, { props: { type } })
    const svg = wrapper.find('svg.icon')
    expect(svg.exists()).toBe(true)
    expect(svg.attributes('viewBox')).toBe('0 0 1024 1024')
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.find('path').exists()).toBe(true)
  })
})

const CONTROL_ICONS: IconType[] = ['plus', 'minus']

describe('inline control icons', () => {
  it.each(CONTROL_ICONS)('renders %s from the ICONS map as a hidden 24 glyph', (type) => {
    const wrapper = mount(Icon, { props: { type } })
    const svg = wrapper.find('svg')

    expect(svg.exists()).toBe(true)
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('viewBox')).toBe('0 0 24 24')
    expect(svg.attributes('stroke')).toBe('currentColor')
    expect(svg.attributes('stroke-linecap')).toBe('round')
    expect(svg.findAll('line').length).toBeGreaterThan(0)
  })

  it.each(CONTROL_ICONS)('does not hardcode the %s size so it scales from context', (type) => {
    const wrapper = mount(Icon, { props: { type } })
    const svg = wrapper.find('svg')

    expect(svg.attributes('width')).toBeUndefined()
    expect(svg.attributes('height')).toBeUndefined()
  })

  it('sizes the glyph envelope in em so the context icon-size token sets it', () => {
    const style = iconRule()

    expect(style).toMatch(/width:\s*1em/)
    expect(style).toMatch(/height:\s*1em/)
    expect(style).not.toMatch(/(?:width|height):\s*\d+px/)
  })

  it('keeps the envelope in the global sheet so a glyph never depends on Icon being mounted', () => {
    expect(iconSource).not.toContain('<style')
    expect(iconRule()).not.toBe('')
  })
})

describe('inline control icon geometry', () => {
  it('draws plus with the sheet 02 lines', () => {
    const lines = mount(Icon, { props: { type: 'plus' } })
      .findAll('line')
      .map((line) => [line.attributes('x1'), line.attributes('y1'), line.attributes('x2'), line.attributes('y2')])

    expect(lines).toEqual([
      ['12', '6', '12', '18'],
      ['6', '12', '18', '12'],
    ])
  })

  it('draws minus with the sheet 02 line', () => {
    const lines = mount(Icon, { props: { type: 'minus' } })
      .findAll('line')
      .map((line) => [line.attributes('x1'), line.attributes('y1'), line.attributes('x2'), line.attributes('y2')])

    expect(lines).toEqual([['6', '12', '18', '12']])
  })
})


const STROKE_ICON_TYPES = ['copy', 'trash', 'upload', 'download', 'refresh', 'lock', 'search', 'moon', 'sun', 'swap', 'user', 'folder'] as const
const FILLED_ICON_TYPES = ['play', 'pause', 'stop'] as const

describe('semantic control icons', () => {
  it.each(STROKE_ICON_TYPES)('renders %s as a hidden 24 stroke glyph without fixed size', (type) => {
    const wrapper = mount(Icon, { props: { type } })
    const svg = wrapper.find('svg.icon.icon--stroke')

    expect(svg.exists()).toBe(true)
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('viewBox')).toBe('0 0 24 24')
    expect(svg.attributes('fill')).toBe('none')
    expect(svg.attributes('stroke')).toBe('currentColor')
    expect(svg.attributes('width')).toBeUndefined()
    expect(svg.attributes('height')).toBeUndefined()
  })

  it.each(FILLED_ICON_TYPES)('renders %s as a hidden 24 filled glyph without fixed size', (type) => {
    const wrapper = mount(Icon, { props: { type } })
    const svg = wrapper.find('svg.icon')

    expect(svg.exists()).toBe(true)
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('viewBox')).toBe('0 0 24 24')
    expect(svg.attributes('fill')).toBe('currentColor')
    expect(svg.attributes('width')).toBeUndefined()
    expect(svg.attributes('height')).toBeUndefined()
  })

  it('keeps the stroke modifier from being filled by the base icon envelope', () => {
    const wrapper = mount(Icon, { props: { type: 'copy' } })
    expect(wrapper.find('svg').classes()).toContain('icon--stroke')
    expect(iconRule()).toMatch(/&--stroke\s*\{[^}]*fill:\s*none/s)
  })
})

const STROKE_PRIMITIVES = [
  'AutoRotate',
  'Collapse',
  'Copy',
  'Cross',
  'Download',
  'Folder',
  'Fullscreen',
  'Lock',
  'Minus',
  'Moon',
  'OpenEye',
  'ClosedEye',
  'Plus',
  'Refresh',
  'Repeat',
  'ResetView',
  'RotateDown',
  'RotateLeft',
  'RotateRight',
  'RotateUp',
  'Search',
  'Sun',
  'Swap',
  'Trash',
  'Upload',
  'User',
]

describe('stroke svg primitives', () => {
  it.each(STROKE_PRIMITIVES)('%s carries the icon stroke envelope without a fixed size or namespace', (name) => {
    const source = readFileSync(join(process.cwd(), 'src/06-shared/components/svg', `${name}.vue`), 'utf-8')

    const openingTag = source.slice(source.indexOf('<svg'), source.indexOf('>', source.indexOf('<svg')))

    expect(openingTag).toContain('class="icon icon--stroke"')
    expect(openingTag).toContain('aria-hidden="true"')
    expect(openingTag).not.toMatch(/(?<![\w-])(width|height|xmlns)="/)
  })

  it('sizes the eye glyphs from the icon-size token inside the input', () => {
    const inputSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Input.vue'), 'utf-8')

    expect(inputSource).toMatch(/&__eye\s*\{[\s\S]*?\.icon\s*\{[^}]*width:\s*var\(--icon-size\)/)
  })
})

describe('standalone svg icons', () => {
  it.each(['Check.vue', 'Cross.vue', 'ChevronDown.vue', 'OpenEye.vue', 'ClosedEye.vue'])('hides %s from the accessibility tree', (file) => {
    const source = readFileSync(join(process.cwd(), 'src/06-shared/components/svg', file), 'utf-8')
    expect(source).toContain('aria-hidden="true"')
  })

  it.each([
    ['check', Check],
    ['cross', Cross],
  ])('renders %s hidden from the screen reader with the current color stroke', (_name, component) => {
    const wrapper = mount(component)
    const svg = wrapper.find('svg')

    expect(svg.exists()).toBe(true)
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(wrapper.html()).toMatch(/stroke="currentColor"/)
  })
})
