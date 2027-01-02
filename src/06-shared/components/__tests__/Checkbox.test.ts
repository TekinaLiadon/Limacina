import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Checkbox from '../Checkbox.vue'

const componentsDir = join(process.cwd(), 'src/06-shared/components')
const assetsDir = join(process.cwd(), 'src/01-app/assets')

const checkboxSource = readFileSync(join(componentsDir, 'Checkbox.vue'), 'utf-8')
const checkIconSource = readFileSync(join(componentsDir, 'svg/Check.vue'), 'utf-8')
const mixinsScss = readFileSync(join(assetsDir, 'mixins.scss'), 'utf-8')
const colorsScss = readFileSync(join(assetsDir, 'colors.scss'), 'utf-8')

const styleBlock = checkboxSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const mixinBlock = (name: string): string => {
  const start = mixinsScss.search(new RegExp(`@mixin ${name}(?=[ (])`))
  if (start < 0) throw new Error(`Миксин ${name} не найден в mixins.scss`)
  const block = mixinsScss.slice(start)
  const next = block.slice(1).search(/\n@mixin /)
  return next < 0 ? block : block.slice(0, next + 1)
}

const visualStyles = `${styleBlock}\n${mixinBlock('checkbox-box')}`

const pixelToken = (name: string): number => {
  const value = colorsScss.match(new RegExp(`${name}:\\s*(\\d+)px`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в colors.scss`)
  return Number(value)
}

const tokenValue = (name: string): string => {
  const value = colorsScss.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1]
  if (!value) throw new Error(`Токен ${name} не найден в colors.scss`)
  return value.trim()
}

describe('Checkbox', () => {
  it('keeps modelValue, label and the native checkbox input', () => {
    const wrapper = mount(Checkbox, { props: { modelValue: true, label: 'Анимации интерфейса' } })
    const input = wrapper.find('input.checkbox__input')

    expect(wrapper.element.tagName).toBe('LABEL')
    expect(wrapper.find('label.checkbox > input.checkbox__input').exists()).toBe(true)
    expect(wrapper.classes()).toContain('checkbox')
    expect(input.attributes('type')).toBe('checkbox')
    expect((input.element as HTMLInputElement).checked).toBe(true)
    expect(wrapper.find('.checkbox__box').exists()).toBe(true)
    expect(wrapper.find('.checkbox__label').text()).toBe('Анимации интерфейса')
  })

  it('draws the check mark only while the value is set', async () => {
    const wrapper = mount(Checkbox, { props: { modelValue: false } })
    expect(wrapper.find('.check-icon').exists()).toBe(false)

    await wrapper.setProps({ modelValue: true })
    expect(wrapper.findAll('.check-icon')).toHaveLength(1)
  })

  it('emits update:modelValue when the native input changes', async () => {
    const wrapper = mount(Checkbox, { props: { modelValue: false } })
    await wrapper.find('input').setValue(true)

    expect(wrapper.emitted('update:modelValue')).toEqual([[true]])
  })

  it('marks the disabled checkbox and disables the input', () => {
    const wrapper = mount(Checkbox, { props: { modelValue: false, disabled: true } })
    const input = wrapper.find('input')

    expect(wrapper.classes()).toContain('checkbox--disabled')
    expect(input.attributes('disabled')).toBeDefined()
  })

  it('draws an 18px box shifted one pixel down with the badge radius', () => {
    expect(visualStyles).toMatch(/width:\s*var\(--checkbox-size\)/)
    expect(visualStyles).toMatch(/height:\s*var\(--checkbox-size\)/)
    expect(visualStyles).toContain('var(--radius-badge)')
    expect(visualStyles).toMatch(/(?:margin-top|top|transform)[^;]*1px/)
  })

  it('fills the checked box with the accent, a 12px check and a bottom inset', () => {
    expect(styleBlock).toContain('var(--login-accent)')
    expect(styleBlock).toMatch(/box-shadow:\s*inset 0 -1px 0 var\(--overlay\)/)
    expect(styleBlock).not.toContain('var(--elevation-inset)')
    expect(checkIconSource).toMatch(/width="12"/)
    expect(checkIconSource).toContain('var(--text-on-accent)')
  })

  it('rings the unchecked box with the elevation inset and strengthens the ring on hover', () => {
    expect(visualStyles).toContain('var(--elevation-inset)')
    expect(visualStyles).toContain('var(--border-strong)')
  })

  it('places the 14px secondary label 26px from the box start', () => {
    expect(styleBlock).toMatch(/gap:\s*var\(--space-8\)/)
    expect(styleBlock).toMatch(/font-size:\s*var\(--text-body-sm\)/)
    expect(styleBlock).toMatch(/color:\s*var\(--login-text-secondary\)/)
    expect(pixelToken('--checkbox-size') + pixelToken('--space-8')).toBe(26)
  })

  it('dims the disabled checkbox to half opacity', () => {
    expect(styleBlock).toMatch(/opacity:\s*0\.5/)
  })

  it('shows the focus ring only for keyboard focus and restyles on hover and press', () => {
    expect(styleBlock).toMatch(/:focus-visible/)
    expect(styleBlock).toMatch(/outline:\s*var\(--focus-ring\)/)
    expect(styleBlock).toMatch(/outline-offset:\s*var\(--focus-ring-offset\)/)

    const mouseFocus = styleBlock
      .split('}')
      .filter((rule) => /:focus(?!-visible)/.test(rule))
    expect(mouseFocus.some((rule) => rule.includes('outline'))).toBe(false)

    expect(styleBlock).toMatch(/:hover/)
    expect(styleBlock).toMatch(/:active/)
    expect(styleBlock).toMatch(/var\(--surface-active\)|var\(--accent-active-bg\)/)
  })

  it('rings focus with the 2px accent ring offset by 2', () => {
    expect(tokenValue('--focus-ring')).toBe('2px solid var(--accent-text)')
    expect(tokenValue('--focus-ring-offset')).toBe('2px')
  })

  it('reuses the switch-pill mixin instead of a new switcher component', () => {
    expect(mixinsScss).toMatch(/@mixin switch-pill/)
    expect(existsSync(join(componentsDir, 'Switch.vue'))).toBe(false)
    expect(checkboxSource).not.toContain('Switch')
  })
})
