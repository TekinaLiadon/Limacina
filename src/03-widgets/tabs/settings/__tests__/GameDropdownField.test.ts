import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import GameDropdownField from '../game/GameDropdownField.vue'

const ROOT = process.cwd()
const fieldSource = readFileSync(join(ROOT, 'src/03-widgets/tabs/settings/game/GameDropdownField.vue'), 'utf-8')
const colorsSource = readFileSync(join(ROOT, 'src/01-app/assets/colors.scss'), 'utf-8')

interface CssRule {
  selector: string
  declarations: Map<string, string>
}

const parseRules = (css: string): CssRule[] => {
  const parsed: CssRule[] = []
  for (const match of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const declarations = new Map<string, string>()
    for (const part of (match[2] ?? '').split(';')) {
      const separator = part.indexOf(':')
      if (separator < 0) continue
      const property = part.slice(0, separator).trim()
      const value = part.slice(separator + 1).trim()
      if (property !== '') declarations.set(property, value)
    }
    parsed.push({ selector: (match[1] ?? '').trim(), declarations })
  }
  return parsed
}

const declarationsOf = (css: string, selector: string): Map<string, string> => {
  const matching = parseRules(css).filter((rule) =>
    rule.selector.split(',').some((part) => part.trim() === selector),
  )
  if (matching.length === 0) throw new Error(`Правило ${selector} не найдено в скомпилированных стилях`)
  return new Map(matching.flatMap((rule) => [...rule.declarations]))
}

const compiledStyle = (): string => {
  const block = /<style[^>]*>([\s\S]*?)<\/style>/.exec(fieldSource)?.[1]
  if (block === undefined) throw new Error('В GameDropdownField.vue нет блока стилей')
  return compileString(block.replace(/@\//g, 'src/'), { loadPaths: [ROOT] }).css
}

const globalTokens = (): Map<string, string> =>
  declarationsOf(compileString(colorsSource, { loadPaths: [ROOT] }).css, ':root')

const pixelValue = (expression: string): number => {
  const tokens = globalTokens()
  const substituted = expression.replace(/var\((--[\w-]+)\)/g, (match: string, name: string) => tokens.get(name) ?? match)
  const { css } = compileString(`.probe { min-width: ${substituted}; }`)
  const value = declarationsOf(css, '.probe').get('min-width') ?? ''
  const match = /^(-?\d+(?:\.\d+)?)px$/.exec(value)
  if (!match?.[1]) throw new Error(`Длина ${expression} не сводится к пикселям`)
  return Number(match[1])
}

const options = [
  { title: 'Полный', value: 'full' },
  { title: 'Только команды', value: 'system' },
  { title: 'Скрыт', value: 'hidden' },
]

const mountField = (modelValue = 'system') =>
  mount(GameDropdownField, { props: { label: 'Видимость чата', options, modelValue } })

describe('GameDropdownField', () => {
  it('renders the label with the selected option and emits the picked value', async () => {
    const wrapper = mountField()

    expect(wrapper.find('.game-dropdown-field__text').text()).toBe('Видимость чата')
    expect(wrapper.find('.select-base__title').text()).toBe('Только команды')

    await wrapper.find('.select-base__value').trigger('click')
    await wrapper.findAll('.select-base-options__item')[2]?.trigger('click')

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual(['hidden'])

    wrapper.unmount()
  })

  it('gives the control the settings min-width through the class the dropdown actually renders', () => {
    const wrapper = mountField()
    const control = wrapper.find('.game-dropdown-field__control')

    expect(control.exists()).toBe(true)
    expect(control.classes()).toContain('select-base')

    const css = compiledStyle()
    expect(declarationsOf(css, '.game-dropdown-field__control').get('min-width')).toBe('var(--settings-control-min-width)')
    const selectors = parseRules(css).flatMap((rule) => rule.selector.split(',').map((part) => part.trim()))
    expect(selectors.some((selector) => selector.includes('.select-base') || selector.includes('.dropdown__value'))).toBe(false)

    wrapper.unmount()
  })

  it('keeps the settings control min width token defined globally', () => {
    expect(globalTokens().get('--settings-control-min-width')).toMatch(/^\d+(?:\.\d+)?px$/)
    expect(pixelValue('var(--settings-control-min-width)')).toBeGreaterThan(0)
  })

  it('opens the options list from the keyboard', async () => {
    const wrapper = mountField()

    const trigger = wrapper.get('.select-base__value')
    expect(trigger.attributes('tabindex')).toBe('0')
    await trigger.trigger('keydown', { key: 'ArrowDown' })

    expect(wrapper.find('.select-base-options').exists()).toBe(true)

    wrapper.unmount()
  })

  it('names the dropdown trigger through the visible row text', () => {
    const wrapper = mountField()

    const textId = wrapper.find('.game-dropdown-field__text').attributes('id')
    expect(textId).toBeTruthy()
    expect(wrapper.find('.select-base__value').attributes('aria-labelledby')).toBe(textId)
    expect(wrapper.find('.select-base__value').attributes('aria-label')).toBeUndefined()

    wrapper.unmount()
  })
})
