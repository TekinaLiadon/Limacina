import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import { stubMatchMedia } from '@/test-support/dom'
import Tooltip from '../Tooltip.vue'

const tooltipSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Tooltip.vue'), 'utf-8')
const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const styleBlock = (): string => {
  const start = tooltipSource.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в Tooltip.vue')
  return tooltipSource.slice(start)
}

const bubbleRule = (): string => {
  const match = styleBlock().match(/\.tooltip__bubble\s*\{([^}]*)\}/)
  if (!match) throw new Error('Правило .tooltip__bubble не найдено в Tooltip.vue')
  return match[1] ?? ''
}

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match) throw new Error(`Токен ${name} не найден в colors.scss`)
  return (match[1] ?? '').trim()
}

const px = (name: string): number => Number(tokenValue(name).replace('px', ''))

const resolvedLineHeight = (rule: string, fontSizePx: number): number => {
  const token = rule.match(/line-height:\s*var\((--[a-z0-9-]+)\)/)?.[1]
  if (!token) throw new Error('line-height не задан токеном')
  const raw = tokenValue(token)
  if (raw.endsWith('px')) return Number(raw.slice(0, -2))
  return Math.round(Number(raw) * fontSizePx)
}


const declareRect = (
  element: Element,
  rect: { left: number; top: number; width: number; height: number },
): void => {
  vi.spyOn(element, 'getBoundingClientRect').mockReturnValue({
    ...rect,
    right: rect.left + rect.width,
    bottom: rect.top + rect.height,
    x: rect.left,
    y: rect.top,
    toJSON: () => rect,
  })
}

const mountTooltip = (props: Record<string, unknown> = {}) =>
  mount(Tooltip, {
    props: { content: 'Подсказка', ...props },
    slots: { default: '<button type="button">Кнопка</button>' },
    attachTo: document.body,
  })

const showBubble = async (wrapper: ReturnType<typeof mountTooltip>): Promise<void> => {
  await wrapper.find('.tooltip').trigger('mouseenter')
  await vi.advanceTimersByTimeAsync(300)
}

describe('Tooltip appearance', () => {
  it('keeps the bubble 24 high through space-4 on space-8 padding and caption 12 on 16', () => {
    const rule = bubbleRule()

    expect(rule).toContain('padding: var(--space-4) var(--space-8)')
    expect(rule).toContain('font-size: var(--text-caption)')
    expect(resolvedLineHeight(rule, px('--text-caption'))).toBe(16)
    expect(px('--space-4') * 2 + resolvedLineHeight(rule, px('--text-caption'))).toBe(24)
  })

  it('draws the bubble on login-bg-form with radius-badge, a border-strong ring and a raised shadow', () => {
    const rule = bubbleRule()

    expect(rule).toContain('background: var(--login-bg-form)')
    expect(rule).toContain('border-radius: var(--radius-badge)')
    expect(rule).toContain('var(--border-strong)')
    expect(rule).toMatch(/box-shadow:[^;]*var\(--elevation-raised\)/)
    expect(rule).toContain('max-width: var(--tooltip-max-width)')
    expect(rule).toContain('color: var(--login-text-primary)')
  })

  it('keeps the pointer off the bubble', () => {
    expect(bubbleRule()).toContain('pointer-events: none')
  })

  it('shows the content inside the bubble', () => {
    const wrapper = mountTooltip({ content: 'Сохранить файл' })

    expect(wrapper.find('.tooltip__bubble').text()).toBe('Сохранить файл')
    wrapper.unmount()
  })

  it('renders the default slot inside the wrapper', () => {
    const wrapper = mountTooltip()

    expect(wrapper.find('.tooltip button').text()).toBe('Кнопка')
    wrapper.unmount()
  })
})

describe('Tooltip placement', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    stubMatchMedia()
    vi.stubGlobal('innerWidth', 1280)
    vi.stubGlobal('innerHeight', 720)
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
    document.body.innerHTML = ''
  })

  it('places the bubble above the element with a gap of 8 when space below is short', async () => {
    const wrapper = mountTooltip()
    declareRect(wrapper.find('.tooltip').element, { left: 600, top: 700, width: 100, height: 20 })
    declareRect(wrapper.find('.tooltip__bubble').element, { left: 0, top: 0, width: 120, height: 24 })

    await showBubble(wrapper)

    const style = wrapper.find('.tooltip__bubble').attributes('style') ?? ''
    expect(style).toContain('top: 668px')
    wrapper.unmount()
  })

  it('places the bubble below the element with a gap of 8 when there is room', async () => {
    const wrapper = mountTooltip()
    declareRect(wrapper.find('.tooltip').element, { left: 600, top: 100, width: 100, height: 20 })
    declareRect(wrapper.find('.tooltip__bubble').element, { left: 0, top: 0, width: 120, height: 24 })

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').attributes('style')).toContain('top: 128px')
    wrapper.unmount()
  })

  it('clamps the bubble to the 8px viewport margin on the left edge', async () => {
    const wrapper = mountTooltip()
    declareRect(wrapper.find('.tooltip').element, { left: 0, top: 100, width: 40, height: 20 })
    declareRect(wrapper.find('.tooltip__bubble').element, { left: 0, top: 0, width: 200, height: 24 })

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').attributes('style')).toContain('left: 8px')
    wrapper.unmount()
  })

  it('clamps the bubble to the 8px viewport margin on the right edge', async () => {
    const wrapper = mountTooltip()
    declareRect(wrapper.find('.tooltip').element, { left: 1240, top: 100, width: 40, height: 20 })
    declareRect(wrapper.find('.tooltip__bubble').element, { left: 0, top: 0, width: 200, height: 24 })

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').attributes('style')).toContain('left: 1072px')
    wrapper.unmount()
  })
})

describe('Tooltip behaviour', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    stubMatchMedia()
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
    document.body.innerHTML = ''
  })

  it('shows the bubble after the hover delay', async () => {
    const wrapper = mountTooltip()
    const bubble = wrapper.find('.tooltip__bubble')
    expect(bubble.isVisible()).toBe(false)

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(true)
    expect(wrapper.find('.tooltip').attributes('aria-describedby')).toBeTruthy()
    wrapper.unmount()
  })

  it('hides the bubble on window resize so the stale position is never shown', async () => {
    const wrapper = mountTooltip()
    await showBubble(wrapper)
    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(true)

    window.dispatchEvent(new Event('resize'))
    await nextTick()

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    expect(wrapper.find('.tooltip').attributes('aria-describedby')).toBe(wrapper.find('.tooltip__bubble').attributes('id'))
    wrapper.unmount()
  })

  it('hides the bubble on window scroll', async () => {
    const wrapper = mountTooltip()
    await showBubble(wrapper)
    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(true)

    window.dispatchEvent(new Event('scroll'))
    await nextTick()

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('hides the bubble on Escape', async () => {
    const wrapper = mountTooltip()
    await showBubble(wrapper)
    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(true)

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await nextTick()

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('does not show for touch-only devices on hover', async () => {
    vi.mocked(window.matchMedia).mockReturnValue({ matches: true } as MediaQueryList)
    const wrapper = mountTooltip()

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('keeps aria-describedby pointing at the hidden bubble before it is shown', () => {
    const wrapper = mountTooltip()
    const bubbleId = wrapper.find('.tooltip__bubble').attributes('id')

    expect(bubbleId).toBeTruthy()
    expect(wrapper.find('.tooltip').attributes('aria-describedby')).toBe(bubbleId)
    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('exposes the bubble as a tooltip role', () => {
    const wrapper = mountTooltip()

    expect(wrapper.find('.tooltip__bubble').attributes('role')).toBe('tooltip')
    wrapper.unmount()
  })

  it('shows the bubble on keyboard focus even for touch-only devices and hides it on focusout', async () => {
    vi.mocked(window.matchMedia).mockReturnValue({ matches: true } as MediaQueryList)
    const wrapper = mountTooltip()

    await wrapper.find('.tooltip').trigger('focusin')
    await vi.advanceTimersByTimeAsync(300)

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(true)
    expect(wrapper.find('.tooltip').attributes('aria-describedby')).toBe(wrapper.find('.tooltip__bubble').attributes('id'))

    await wrapper.find('.tooltip').trigger('focusout')

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('does not show when disabled', async () => {
    const wrapper = mountTooltip({ disabled: true })

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('does not show for empty content', async () => {
    const wrapper = mountTooltip({ content: '   ' })

    await showBubble(wrapper)

    expect(wrapper.find('.tooltip__bubble').isVisible()).toBe(false)
    wrapper.unmount()
  })
})
