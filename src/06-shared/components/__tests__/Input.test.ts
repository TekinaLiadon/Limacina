import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount, type VueWrapper } from '@vue/test-utils'
import { stubScrollIntoView } from '@/test-support/dom'
import Input from '../Input.vue'

const inputSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Input.vue'), 'utf-8')
const mixinsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')
const colorsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
const breakpointsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/breakpoints.scss'), 'utf-8')
const styleBlock = inputSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const compiledStyle = (): string =>
  compileString(styleBlock.replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] }).css

const skipInterpolation = (source: string, start: number): number => {
  let depth = 0
  for (let index = start + 1; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1
    if (source[index] === '}') {
      depth -= 1
      if (depth === 0) return index
    }
  }
  return source.length - 1
}

type StyleRule = { selector: string; declarations: string }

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
  const stack: { head: string; resolved: string; bodyStart: number }[] = []
  let headStart = 0
  for (let index = 0; index < source.length; index += 1) {
    if (source[index] === '#' && source[index + 1] === '{') {
      index = skipInterpolation(source, index)
      continue
    }
    if (source[index] === '{') {
      const raw = source.slice(headStart, index)
      const head = raw.slice(raw.lastIndexOf(';') + 1).trim()
      const parent = stack[stack.length - 1]?.resolved ?? ''
      const resolved = head.includes('&') ? head.replace(/&/g, parent) : parent === '' ? head : `${parent} ${head}`
      stack.push({ head, resolved, bodyStart: index + 1 })
      headStart = index + 1
    } else if (source[index] === '}') {
      const entry = stack.pop()
      if (!entry) continue
      rules.push({
        selector: entry.resolved,
        declarations: ownDeclarations(source.slice(entry.bodyStart, index)),
      })
      headStart = index + 1
    }
  }
  return rules
}

const styleRules = collectRules(styleBlock)

const scrollIntoView = stubScrollIntoView()

afterAll((): void => {
  scrollIntoView.restore()
  vi.restoreAllMocks()
})

const mountInput = (modelValue = '') =>
  mount(Input, {
    props: { modelValue, list: ['alpha', 'alphabet', 'beta'] },
  })

describe('Input', () => {
  it('exposes aria-controls only while the listbox is rendered', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    expect(input.attributes('aria-controls')).toBeUndefined()

    await input.trigger('focus')
    const listbox = wrapper.find('[role="listbox"]')
    expect(listbox.exists()).toBe(true)
    expect(input.attributes('aria-controls')).toBe(listbox.attributes('id'))

    await input.trigger('focusout')
    expect(wrapper.find('[role="listbox"]').exists()).toBe(false)
    expect(input.attributes('aria-controls')).toBeUndefined()
  })

  it('omits aria-controls when the filtered list is empty', async () => {
    const wrapper = mount(Input, {
      props: { modelValue: 'zzz', list: ['alpha'] },
    })
    const input = wrapper.find('input')
    await input.trigger('focus')

    expect(wrapper.find('[role="listbox"]').exists()).toBe(false)
    expect(input.attributes('aria-controls')).toBeUndefined()
  })

  it('opens the filtered dropdown on focus', async () => {
    const wrapper = mountInput()
    await wrapper.find('input').trigger('focus')

    expect(wrapper.findAll('.input__dropdown-item')).toHaveLength(3)
  })

  it('resets the active suggest when the filtered list changes', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')

    const staleItems = wrapper.findAll('.input__dropdown-item')
    const [, , third] = staleItems
    expect(third).toBeDefined()
    await third?.trigger('mousemove')
    expect(third?.classes()).toContain('input__dropdown-item--active')

    await wrapper.setProps({ modelValue: 'al' })

    const filtered = wrapper.findAll('.input__dropdown-item')
    expect(filtered).toHaveLength(2)
    expect(filtered[0]?.classes()).toContain('input__dropdown-item--active')
    expect(filtered[1]?.classes()).not.toContain('input__dropdown-item--active')
    expect(input.attributes('aria-activedescendant')).toMatch(/-opt-0$/)
  })

  it('selects the first filtered suggest on Enter after typing', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')

    await input.setValue('al')
    await wrapper.setProps({ modelValue: 'al' })
    await input.trigger('keydown', { key: 'Enter' })

    const emissions = wrapper.emitted('update:modelValue')
    const lastEmission = emissions?.[emissions.length - 1]
    expect(lastEmission).toEqual(['alpha'])
  })

  it('moves the active suggest with arrows and wraps at the ends', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')

    await input.trigger('keydown', { key: 'ArrowDown' })
    let items = wrapper.findAll('.input__dropdown-item')
    expect(items[1]?.classes()).toContain('input__dropdown-item--active')

    await input.trigger('keydown', { key: 'ArrowUp' })
    await input.trigger('keydown', { key: 'ArrowUp' })
    items = wrapper.findAll('.input__dropdown-item')
    expect(items[2]?.classes()).toContain('input__dropdown-item--active')
    expect(input.attributes('aria-activedescendant')).toMatch(/-opt-2$/)
  })

  it('selects the active suggest on Enter after arrow navigation', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')

    await input.trigger('keydown', { key: 'ArrowDown' })
    await input.trigger('keydown', { key: 'ArrowDown' })
    await input.trigger('keydown', { key: 'Enter' })

    const emissions = wrapper.emitted('update:modelValue')
    const lastEmission = emissions?.[emissions.length - 1]
    expect(lastEmission).toEqual(['beta'])
  })

  it('prevents the default action for a handled key', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')

    const event = new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true })
    input.element.dispatchEvent(event)

    expect(event.defaultPrevented).toBe(true)
  })

  it('scrolls the active suggest into view on arrow navigation', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')
    await nextTick()
    scrollIntoView.reset()

    await input.trigger('keydown', { key: 'ArrowDown' })
    await nextTick()

    const items = wrapper.findAll('.input__dropdown-item')
    expect(scrollIntoView.calls).toEqual([items[1]?.element])
  })
})

describe('Input numeric mode', () => {
  it('returns the typed number for a numeric input', async () => {
    let limit: number | null = null
    const wrapper = mount(Input, { props: { modelValue: limit, type: 'number' } })
    const input = wrapper.find('input')
    expect(input.attributes('type')).toBe('number')

    await input.setValue('256')

    const emissions = wrapper.emitted('update:modelValue')
    const lastEmission = emissions?.[emissions.length - 1]
    expect(lastEmission).toEqual([256])

    wrapper.unmount()
  })

  it('returns null for a cleared numeric input', async () => {
    let limit: number | null = 256
    const wrapper = mount(Input, { props: { modelValue: limit, type: 'number' } })

    await wrapper.find('input').setValue('')

    const emissions = wrapper.emitted('update:modelValue')
    const lastEmission = emissions?.[emissions.length - 1]
    expect(lastEmission).toEqual([null])

    wrapper.unmount()
  })

  it('steps the value with the custom arrows', async () => {
    const wrapper = mount(Input, {
      props: { modelValue: 10, type: 'number' },
      attrs: { min: 1, max: 20, step: 2 },
    })

    await wrapper.find('[aria-label="Увеличить значение"]').trigger('click')
    let emissions = wrapper.emitted('update:modelValue')
    expect(emissions?.[emissions.length - 1]).toEqual([12])

    await wrapper.find('[aria-label="Уменьшить значение"]').trigger('click')
    emissions = wrapper.emitted('update:modelValue')
    expect(emissions?.[emissions.length - 1]).toEqual([8])

    wrapper.unmount()
  })

  it('clamps arrow stepping at the numeric bounds', async () => {
    const atMin = mount(Input, {
      props: { modelValue: 1, type: 'number' },
      attrs: { min: 1 },
    })
    await atMin.find('[aria-label="Уменьшить значение"]').trigger('click')
    let emissions = atMin.emitted('update:modelValue')
    expect(emissions?.[emissions.length - 1]).toEqual([1])
    atMin.unmount()

    const atMax = mount(Input, {
      props: { modelValue: 20, type: 'number' },
      attrs: { max: 20 },
    })
    await atMax.find('[aria-label="Увеличить значение"]').trigger('click')
    emissions = atMax.emitted('update:modelValue')
    expect(emissions?.[emissions.length - 1]).toEqual([20])
    atMax.unmount()
  })

  it('renders the stepper only for numeric inputs', () => {
    const numeric = mount(Input, { props: { modelValue: 5, type: 'number' } })
    expect(numeric.findAll('.input__step')).toHaveLength(2)
    numeric.unmount()

    const text = mountInput()
    expect(text.findAll('.input__step')).toHaveLength(0)
    text.unmount()
  })

  it('starts from the minimum when stepping an empty bounded field', async () => {
    const wrapper = mount(Input, {
      props: { modelValue: null, type: 'number' },
      attrs: { min: 1 },
    })

    await wrapper.find('[aria-label="Увеличить значение"]').trigger('click')
    const emissions = wrapper.emitted('update:modelValue')
    expect(emissions?.[emissions.length - 1]).toEqual([1])

    wrapper.unmount()
  })

  it('emits change with the committed numeric value', async () => {
    const wrapper = mount(Input, {
      props: { modelValue: 10, type: 'number' },
    })

    await wrapper.find('input').setValue('12')
    const emissions = wrapper.emitted('change')
    expect(emissions?.[emissions.length - 1]).toEqual([12])

    wrapper.unmount()
  })

  it('emits null as change when the numeric field is cleared', async () => {
    const wrapper = mount(Input, {
      props: { modelValue: 10, type: 'number' },
    })

    await wrapper.find('input').setValue('')
    const emissions = wrapper.emitted('change')
    expect(emissions?.[emissions.length - 1]).toEqual([null])

    wrapper.unmount()
  })

  it('steps from an uncommitted typed value', async () => {
    const wrapper = mount(Input, {
      props: { modelValue: 5, type: 'number' },
    })
    const element = wrapper.find('input').element as HTMLInputElement
    element.value = '7'

    await wrapper.find('[aria-label="Увеличить значение"]').trigger('click')
    const emissions = wrapper.emitted('update:modelValue')
    expect(emissions?.[emissions.length - 1]).toEqual([8])

    wrapper.unmount()
  })
})

describe('Input combobox semantics', () => {
  it('omits the combobox role and popup attributes without a list', () => {
    const wrapper = mount(Input, { props: { modelValue: '' } })

    const input = wrapper.find('input')
    expect(input.attributes('role')).toBeUndefined()
    expect(input.attributes('aria-haspopup')).toBeUndefined()
    expect(input.attributes('aria-expanded')).toBeUndefined()

    wrapper.unmount()
  })

  it('announces combobox semantics when a list is configured', () => {
    const wrapper = mountInput()

    const input = wrapper.find('input')
    expect(input.attributes('role')).toBe('combobox')
    expect(input.attributes('aria-haspopup')).toBe('listbox')
    expect(input.attributes('aria-expanded')).toBe('false')

    wrapper.unmount()
  })

  it('names the listbox with the label, the placeholder, or a fallback', async () => {
    const labeled = mount(Input, {
      props: { modelValue: '', list: ['alpha'], label: 'Ник' },
    })
    await labeled.find('input').trigger('focus')
    expect(labeled.find('[role="listbox"]').attributes('aria-label')).toBe('Ник')
    labeled.unmount()

    const hinted = mount(Input, {
      props: { modelValue: '', list: ['alpha'], placeholder: 'Введите ник' },
    })
    await hinted.find('input').trigger('focus')
    expect(hinted.find('[role="listbox"]').attributes('aria-label')).toBe('Введите ник')
    hinted.unmount()

    const bare = mountInput()
    await bare.find('input').trigger('focus')
    expect(bare.find('[role="listbox"]').attributes('aria-label')).toBe('Варианты')
    bare.unmount()
  })
})

describe('Input near the bottom edge', () => {
  const originalInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight')
  const originalOffsetHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight')

  beforeAll((): void => {
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(
      (): DOMRect =>
        ({
          top: 700,
          bottom: 780,
          left: 0,
          right: 300,
          width: 300,
          height: 80,
          x: 0,
          y: 700,
          toJSON: (): DOMRect => ({}) as DOMRect,
        }) as DOMRect,
    )
    vi.spyOn(window, 'getComputedStyle').mockImplementation(
      (): CSSStyleDeclaration =>
        ({
          paddingTop: '4px',
          paddingBottom: '6px',
          rowGap: '2px',
        }) as CSSStyleDeclaration,
    )
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 800 })
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', { configurable: true, get: (): number => 40 })
  })

  afterAll((): void => {
    if (originalInnerHeight) Object.defineProperty(window, 'innerHeight', originalInnerHeight)
    if (originalOffsetHeight) Object.defineProperty(HTMLElement.prototype, 'offsetHeight', originalOffsetHeight)
  })

  it('flips the dropdown above and binds the measured max-height', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')
    await input.trigger('focus')
    await nextTick()

    const dropdown = wrapper.find('.input__dropdown')
    expect(dropdown.classes()).toContain('input__dropdown--up')
    expect(dropdown.attributes('style')).toContain('max-height: 134px')
  })
})

const rootTokens = new Map<string, string>()
for (const source of [colorsScss, readFileSync(join(process.cwd(), 'src/01-app/assets/themes/default-dark.scss'), 'utf-8')]) {
  for (const match of source.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)) {
    const [, name, value] = match
    if (name !== undefined && value !== undefined) rootTokens.set(`--${name}`, value.trim())
  }
}

const resolveTokens = (value: string): string => {
  let current = value.trim()
  for (let round = 0; round < 10 && current.includes('var('); round += 1) {
    current = current.replace(/var\((--[a-z0-9-]+)(?:\s*,\s*([^)]+))?\)/g, (_whole, name: string, fallback: string | undefined) => rootTokens.get(name) ?? fallback ?? `var(${name})`)
  }
  return current.trim()
}

const declarationsMap = (declarations: string): Map<string, string> => {
  const map = new Map<string, string>()
  for (const match of declarations.matchAll(/([a-z-]+)\s*:\s*([^;]+);/g)) {
    const [, property, value] = match
    if (property !== undefined && value !== undefined) map.set(property, value.trim())
  }
  return map
}

const evaluateCalc = (expression: string): number => {
  const terms = expression.match(/[-+]?\s*\d+(?:\.\d+)?/g) ?? []
  return terms.reduce((sum, term) => sum + Number(term.replace(/\s+/g, '')), 0)
}

const pxOf = (value: string): number => {
  const resolved = resolveTokens(value)
  const calc = resolved.match(/calc\(([^)]*)\)/)?.[1]
  if (calc !== undefined) return evaluateCalc(calc)
  const match = resolved.match(/(-?\d+(?:\.\d+)?)px/)
  return match?.[1] === undefined ? Number.NaN : Number(match[1])
}

const maximumOf = (declarations: string, property: RegExp): number => {
  const values: number[] = []
  for (const [name, value] of declarationsMap(declarations)) {
    if (property.test(name)) values.push(pxOf(value))
  }
  return values.length === 0 ? Number.NaN : Math.max(...values)
}

const spacingValues = (declarations: string): number[] => {
  const values: number[] = []
  for (const [name, value] of declarationsMap(declarations)) {
    if (/(gap|margin|padding)/.test(name)) values.push(pxOf(value))
  }
  return values
}

const rulesFor = (pattern: RegExp): StyleRule[] => styleRules.filter(rule => pattern.test(rule.selector))

const matchingBrace = (source: string, open: number): number => {
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1
    if (source[index] === '}') {
      depth -= 1
      if (depth === 0) return index
    }
  }
  return source.length
}

const matchingParen = (source: string, open: number): number => {
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '(') depth += 1
    if (source[index] === ')') {
      depth -= 1
      if (depth === 0) return index
    }
  }
  return source.length
}

const splitTopLevel = (text: string): string[] => {
  const parts: string[] = []
  let depth = 0
  let current = ''
  for (const char of text) {
    if (char === '(') depth += 1
    if (char === ')') depth -= 1
    if (char === ',' && depth === 0) {
      parts.push(current.trim())
      current = ''
      continue
    }
    current += char
  }
  if (current.trim() !== '') parts.push(current.trim())
  return parts
}

const mixinDefinition = (name: string): { params: string[]; body: string } | undefined => {
  const start = mixinsScss.search(new RegExp(`@mixin ${name}(?=[ (])`))
  if (start < 0) return undefined
  const rest = mixinsScss.slice(start)
  const openParen = rest.indexOf('(')
  const openBrace = rest.indexOf('{')
  if (openBrace < 0) return undefined
  const params = openParen >= 0 && openParen < openBrace ? splitTopLevel(rest.slice(openParen + 1, matchingParen(rest, openParen))) : []
  return { params, body: rest.slice(openBrace + 1, matchingBrace(rest, openBrace)) }
}

const bindMixinArgs = (params: string[], args: string[]): Map<string, string> => {
  const bound = new Map<string, string>()
  const positional: string[] = []
  for (const arg of args) {
    const named = arg.match(/^\$([a-z0-9-]+)\s*:\s*([\s\S]+)$/)
    if (named?.[1] !== undefined && named[2] !== undefined) bound.set(named[1], named[2].trim())
    else positional.push(arg)
  }
  params.forEach((param, index) => {
    const [, name, fallback] = param.match(/^\$([a-z0-9-]+)(?:\s*:\s*([\s\S]+))?$/ ) ?? []
    if (name === undefined) return
    if (bound.has(name)) return
    const value = positional[index]
    if (value !== undefined) bound.set(name, value)
    else if (fallback !== undefined) bound.set(name, fallback.trim())
  })
  return bound
}

const expandMixins = (declarations: string): string =>
  declarations.replace(/@include\s+mixins\.([a-z0-9-]+)(?:\(([^)]*)\))?\s*;/g, (_whole, name: string, argText: string | undefined) => {
    const definition = mixinDefinition(name)
    if (!definition) return ''
    const { params, body: template } = definition
    const args = argText === undefined ? [] : splitTopLevel(argText)
    const bound = bindMixinArgs(params, args)
    let body = template
    for (const [param, value] of bound) body = body.replace(new RegExp(`\\$${param}\\b`, 'g'), value)
    return expandMixins(body)
  })

const declarationsOf = (rules: StyleRule[]): string => expandMixins(rules.map(rule => rule.declarations).join('\n'))

describe('TC-11: Input contract and attributes', () => {
  it('TC-11: keeps modelValue and the list and emits update:modelValue and change', async () => {
    const wrapper = mountInput('alpha')
    const input = wrapper.find('input')

    expect((input.element as HTMLInputElement).value).toBe('alpha')

    await input.setValue('alphabeta')
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual(['alphabeta'])
    expect(wrapper.emitted('change')?.[0]).toEqual(['alphabeta'])
  })

  it('TC-11: keeps inheritAttrs false, the class on the root and the rest on the input', () => {
    const wrapper = mount(Input, {
      props: { modelValue: '' },
      attrs: { class: 'root-probe', maxlength: '5', 'data-probe': 'keep' },
    })
    const input = wrapper.find('input')

    expect(wrapper.classes()).toContain('root-probe')
    expect(wrapper.classes()).toContain('input__core')
    expect(input.classes()).not.toContain('root-probe')
    expect(input.attributes('maxlength')).toBe('5')
    expect(input.attributes('data-probe')).toBe('keep')
  })

  it('TC-11: keeps the consumer class given as an object or an array on the root', () => {
    const wrapper = mount(Input, {
      props: { modelValue: '' },
      attrs: { class: [{ 'root-object': true, 'root-off': false }, ['root-array']] },
    })

    expect(wrapper.classes()).toContain('input__core')
    expect(wrapper.classes()).toContain('root-object')
    expect(wrapper.classes()).toContain('root-array')
    expect(wrapper.classes()).not.toContain('root-off')
    expect(wrapper.find('input').classes()).not.toContain('root-object')
  })

  it('never crashes on a numeric model with a suggestion list', async () => {
    const wrapper = mount(Input, { props: { modelValue: 42, list: ['alpha'] } })
    const input = wrapper.find('input')

    await input.trigger('focus')

    expect(wrapper.findAll('.input__dropdown-item')).toHaveLength(1)
    expect(input.attributes('aria-expanded')).toBe('true')
  })

  it('TC-11: keeps the aria attributes passed by the consumer', () => {
    const wrapper = mount(Input, {
      props: { modelValue: '' },
      attrs: { 'aria-label': 'Имя от потребителя', 'aria-invalid': 'false', 'aria-describedby': 'consumer-hint' },
    })
    const input = wrapper.find('input')

    expect(input.attributes('aria-label')).toBe('Имя от потребителя')
    expect(input.attributes('aria-invalid')).toBe('false')
    expect(input.attributes('aria-describedby')).toBe('consumer-hint')
  })

  it('TC-11: lets the ariaLabel, invalid and hint props win over consumer aria attributes', () => {
    const wrapper = mount(Input, {
      props: { modelValue: '', ariaLabel: 'Из опций', invalid: true, hint: 'Из опций' },
      attrs: { 'aria-label': 'От потребителя', 'aria-invalid': 'false', 'aria-describedby': 'consumer-hint' },
    })
    const input = wrapper.find('input')
    const describedBy = input.attributes('aria-describedby')

    expect(input.attributes('aria-label')).toBe('Из опций')
    expect(input.attributes('aria-invalid')).toBe('true')
    expect(describedBy).not.toBe('consumer-hint')
    expect(wrapper.find(`[id="${describedBy}"]`).text()).toBe('Из опций')
  })

  it('TC-11: keeps the align, readonly and disabled props on the input', () => {
    const wrapper = mount(Input, {
      props: { modelValue: 'x', align: 'center', readonly: true, disabled: true },
    })
    const input = wrapper.find('input')

    expect(input.classes()).toContain('input__text--center')
    expect(input.classes()).toContain('input__text--disabled')
    expect(input.attributes('readonly')).toBeDefined()
    expect(input.attributes('disabled')).toBeDefined()
  })

  it('TC-11: opens the suggestion list on focus and selects a variant from it', async () => {
    const wrapper = mountInput()
    const input = wrapper.find('input')

    await input.trigger('focus')
    expect(wrapper.findAll('.input__dropdown-item')).toHaveLength(3)

    await input.trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('update:modelValue')).toEqual([['alpha']])
    expect(wrapper.find('[role="listbox"]').exists()).toBe(false)
  })

  it('TC-11: keeps the password eye toggling the input type and its pressed state', async () => {
    const wrapper = mount(Input, { props: { modelValue: 'secret', type: 'password' } })
    const eye = wrapper.find('.input__eye')

    expect(eye.attributes('aria-label')).toBe('Показать пароль')
    expect(eye.attributes('aria-pressed')).toBe('false')
    expect(wrapper.find('input').attributes('type')).toBe('password')

    await eye.trigger('click')

    expect(wrapper.find('input').attributes('type')).toBe('text')
    expect(wrapper.find('.input__eye').attributes('aria-label')).toBe('Скрыть пароль')
    expect(wrapper.find('.input__eye').attributes('aria-pressed')).toBe('true')
  })

  it('TC-11: keeps the label row layout of the 420 container query', () => {
    const containerRules = rulesFor(/@container/)

    expect(breakpointsScss).toMatch(/\$input-row-container:\s*420px/)
    expect(inputSource).toMatch(/@use '@\/01-app\/assets\/breakpoints'/)
    expect(inputSource).not.toMatch(/\$input-row-container:\s*420px/)
    expect(containerRules.length).toBeGreaterThan(0)
    expect(declarationsOf(containerRules)).toMatch(/flex-direction:\s*row/)
  })

  it('TC-11: applies the label row layout only to labeled fields so an unlabeled field fills its core', () => {
    const plain = mount(Input, { props: { modelValue: '' } })
    expect(plain.find('.input__field').classes()).not.toContain('input__field--labeled')

    const labeled = mount(Input, { props: { modelValue: '', label: 'Никнейм' } })
    expect(labeled.find('.input__field').classes()).toContain('input__field--labeled')
  })

  it('TC-11: compiles the 420 container query onto the real Input classes', () => {
    const css = compiledStyle()
    const containerStart = css.indexOf('@container')
    expect(containerStart).toBeGreaterThan(-1)
    const containerBlock = css.slice(containerStart, matchingBrace(css, css.indexOf('{', containerStart)) + 1)

    expect(containerBlock).toMatch(/^@container \(min-width: 420px\)/)
    expect(containerBlock).not.toMatch(/\$/)
    expect(containerBlock).toMatch(/\.input__field--labeled\s*\{[^}]*flex-direction:\s*row/)
    expect(containerBlock).toMatch(/\.input__field--labeled\s+\.input__label\s*\{[^}]*margin-bottom:\s*0/)
    expect(containerBlock).toMatch(/\.input__field--labeled\s+\.input__wrapper\s*\{[^}]*flex:\s*1/)
    const containerClasses = (containerBlock.match(/\.input[\w-]*/g) ?? []).map(token => token.slice(1))
    expect(containerClasses).not.toContain('input')
  })

  it('TC-11: compiles only classes rendered by the Input component', () => {
    const css = compiledStyle()
    const markup = inputSource.slice(0, inputSource.indexOf('<style'))
    const used = new Set(markup.match(/input__[a-z0-9-]+/g) ?? [])
    const compiled = new Set((css.match(/\.input[\w-]*/g) ?? []).map(token => token.slice(1)))

    expect(compiled.size).toBeGreaterThan(0)
    expect([...compiled].filter(name => !used.has(name))).toEqual([])
  })

  it('TC-11: draws the label as 14 on 20 medium secondary text 28px above the field', () => {
    const labelRules = styleRules.filter(rule => /__label/.test(rule.selector) && !/@container/.test(rule.selector))
    const labelDeclarations = declarationsOf(labelRules)
    const labelLine = maximumOf(labelDeclarations, /^line-height$/)
    const labelMargin = maximumOf(labelDeclarations, /^margin-bottom$/)

    expect(maximumOf(labelDeclarations, /^font-size$/)).toBe(14)
    expect(labelLine).toBe(20)
    expect(labelDeclarations).toMatch(/font-weight:\s*(var\(--weight-medium\)|500)/)
    expect(labelDeclarations).not.toMatch(/text-transform:\s*uppercase/)
    expect(labelDeclarations).toContain('var(--login-text-secondary)')

    const fieldDeclarations = declarationsOf(styleRules.filter(rule => /input__field$/.test(rule.selector)))
    const fieldGap = maximumOf(fieldDeclarations, /^gap$/)
    expect(fieldGap).toBe(8)
    expect(labelLine + fieldGap + (Number.isFinite(labelMargin) ? labelMargin : 0)).toBe(28)
  })
})

describe('TC-12: Input focus, error and hint', () => {
  const fieldRules = (state: RegExp): StyleRule[] =>
    styleRules.filter(rule => /__text|__wrapper|__field/.test(rule.selector) && state.test(rule.selector))

  it('TC-12: rests on a 40px input surface with the subtle ring', () => {
    const restRules = styleRules.filter(
      rule =>
        /__text|__wrapper/.test(rule.selector)
        && !/__dropdown|__eye|__step|__label/.test(rule.selector)
        && !/:hover|:focus|invalid|error|--disabled/.test(rule.selector),
    )
    const restDeclarations = declarationsOf(restRules)

    expect(maximumOf(restDeclarations, /^min-height$/)).toBe(40)
    expect(restDeclarations).toContain('var(--radius-input)')
    expect(restDeclarations).toContain('var(--surface-input)')
    expect(restDeclarations).toContain('var(--border-subtle)')
  })

  it('TC-12: hover strengthens only the ring and keeps the input surface', () => {
    const hoverDeclarations = declarationsOf(fieldRules(/:hover/))

    expect(hoverDeclarations).toContain('var(--border-strong)')
    expect(hoverDeclarations).not.toContain('var(--surface-hover)')
  })

  it('TC-12: focus draws the strong ring and the full accent ring instead of a bottom-only line', () => {
    const focusDeclarations = declarationsOf(fieldRules(/:focus/))

    expect(focusDeclarations).toContain('var(--border-strong)')
    expect(focusDeclarations).toContain('var(--ring-accent)')
    expect(focusDeclarations).not.toMatch(/inset 0 -2px 0/)
  })

  it('TC-12: error draws the error ring and the full 2px error ring instead of a bottom-only line', () => {
    const errorDeclarations = declarationsOf(styleRules.filter(rule => /invalid|error/.test(rule.selector)))

    expect(errorDeclarations).toContain('var(--error-border)')
    expect(errorDeclarations).toMatch(/inset 0 0 0 2px var\(--error\)/)
    expect(errorDeclarations).not.toMatch(/inset 0 -2px 0/)
  })

  it('TC-12: renders the hint under the field and links it to the input', () => {
    const wrapper = mount(Input, { props: { modelValue: '', hint: 'Не более 20 символов' } })
    const describedBy = wrapper.find('input').attributes('aria-describedby')
    const hint = describedBy === undefined ? undefined : wrapper.find(`[id="${describedBy}"]`)

    expect(hint?.exists()).toBe(true)
    expect(hint?.text()).toBe('Не более 20 символов')
    expect(hint?.element.closest('.input__field, .input__core')).not.toBeNull()
    expect(wrapper.find('input').attributes('aria-invalid')).toBeUndefined()
  })

  it('TC-12: marks the invalid field and describes it by the hint', () => {
    const wrapper = mount(Input, {
      props: { modelValue: '', hint: 'Обязательное поле', invalid: true },
    })
    const input = wrapper.find('input')

    expect(input.attributes('aria-invalid')).toBe('true')
    expect(input.attributes('aria-describedby')).toBeTruthy()
    expect(wrapper.find(`[id="${input.attributes('aria-describedby')}"]`).text()).toBe('Обязательное поле')
  })

  it('TC-12: styles the hint as a 12px caption 6px under the field, muted in rest and error when invalid', () => {
    const wrapper = mount(Input, { props: { modelValue: '', hint: 'Подсказка', invalid: true } })
    const describedBy = wrapper.find('input').attributes('aria-describedby')
    const hint = describedBy === undefined ? undefined : wrapper.find(`[id="${describedBy}"]`)
    const hintClasses = hint?.exists() ? hint.classes() : []

    expect(hintClasses.length).toBeGreaterThan(0)
    const hintPattern = new RegExp(hintClasses.map(name => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|'))
    const hintRules = styleRules.filter(rule => hintPattern.test(rule.selector))
    const hintDeclarations = declarationsOf(hintRules)

    expect(hintDeclarations).toMatch(/font-size:\s*var\(--text-caption\)/)
    expect(hintDeclarations).toContain('var(--login-text-muted)')
    expect(hintDeclarations).toContain('var(--error)')

    const nearHint = [...hintRules, ...styleRules.filter(rule => /input__field$/.test(rule.selector))]
    const gaps = nearHint.flatMap(rule => spacingValues(rule.declarations))
    expect(gaps).toContain(6)
  })

  it('TC-12: colors the resting hint muted and the invalid hint with the error tone', () => {
    const resting = mount(Input, { props: { modelValue: '', hint: 'Подсказка' } })
    expect(resting.find('.input__hint').classes()).not.toContain('input__hint--error')
    const restingDeclarations = declarationsOf(styleRules.filter(rule => rule.selector === '.input__hint'))
    expect(restingDeclarations).toContain('var(--login-text-muted)')
    expect(restingDeclarations).not.toContain('var(--error)')

    const invalid = mount(Input, { props: { modelValue: '', hint: 'Подсказка', invalid: true } })
    expect(invalid.find('.input__hint').classes()).toContain('input__hint--error')
    const errorDeclarations = declarationsOf(styleRules.filter(rule => rule.selector === '.input__hint--error'))
    expect(errorDeclarations).toContain('var(--error)')
  })
})

const accessibleName = (wrapper: VueWrapper): string => {
  const input = wrapper.find('input')
  const labelledBy = input.attributes('aria-labelledby')
  if (labelledBy) {
    const label = wrapper.find(`#${labelledBy}`)
    if (label.exists()) return label.text()
  }
  const id = input.attributes('id')
  const linked = id === undefined ? undefined : wrapper.find(`label[for="${id}"]`)
  if (linked?.exists()) return linked.text()
  const ariaLabel = input.attributes('aria-label')
  if (ariaLabel) return ariaLabel
  return input.attributes('placeholder') ?? ''
}

describe('TC-13: Input accessible name and compact field', () => {
  it('TC-13: binds a visible label to the field through for and id', () => {
    const wrapper = mount(Input, { props: { modelValue: '', label: 'Ник' } })
    const label = wrapper.find('label')
    const input = wrapper.find('input')

    expect(label.exists()).toBe(true)
    expect(label.text()).toBe('Ник')
    expect(label.attributes('for')).toBe(input.attributes('id'))
    expect(accessibleName(wrapper)).toBe('Ник')
  })

  it('TC-13: names an unlabelled field by ariaLabel, then by the placeholder', () => {
    const ariaLabelled = mount(Input, { props: { modelValue: '', ariaLabel: 'Поиск по модам', placeholder: 'Третье' } })
    expect(accessibleName(ariaLabelled)).toBe('Поиск по модам')
    expect(ariaLabelled.find('input').attributes('aria-label')).toBe('Поиск по модам')

    const placeholderOnly = mount(Input, { props: { modelValue: '', placeholder: 'Введите ник' } })
    expect(accessibleName(placeholderOnly)).toBe('Введите ник')
  })

  it('TC-13: keeps the visible label as the name instead of an ariaLabel', () => {
    const labelled = mount(Input, { props: { modelValue: '', label: 'Ник', ariaLabel: 'Другое', placeholder: 'Третье' } })

    expect(accessibleName(labelled)).toBe('Ник')
  })

  it('TC-13: never writes an empty aria-label', () => {
    const wrapper = mount(Input, { props: { modelValue: '', ariaLabel: '' } })

    expect(wrapper.find('input').attributes('aria-label')).not.toBe('')
    expect(wrapper.find('input').attributes('aria-label')).toBeUndefined()
  })

  it('TC-13: draws the compact value in mono 12 on 16 with tabular numbers', () => {
    const wrapper = mountInput()
    expect(wrapper.find('input').classes()).not.toContain('input__text--compact')

    const compact = mount(Input, { props: { modelValue: '42', size: 'compact' } })
    expect(compact.find('input').classes()).toContain('input__text--compact')

    const baseDeclarations = declarationsOf(styleRules.filter(rule => /\$input-row|input__text$/.test(rule.selector) && !/--compact/.test(rule.selector)))
    const compactDeclarations = declarationsOf(styleRules.filter(rule => /--compact/.test(rule.selector)))
    const merged = new Map([...declarationsMap(baseDeclarations), ...declarationsMap(compactDeclarations)])

    expect(merged.get('font-family')).toBe('var(--font-mono)')
    expect(pxOf(merged.get('font-size') ?? '')).toBe(12)
    expect(pxOf(merged.get('line-height') ?? '')).toBe(16)
    expect(merged.get('font-variant-numeric')).toBe('tabular-nums')
  })

  it('TC-13: renders the action slot and reserves 40px for it on the right', () => {
    const wrapper = mount(Input, {
      props: { modelValue: '' },
      slots: { action: '<span class="action-probe">КБ/с</span>' },
    })

    const action = wrapper.find('.input__action')
    expect(action.exists()).toBe(true)
    expect(action.find('.action-probe').text()).toBe('КБ/с')

    const actionDeclarations = declarationsOf(rulesFor(/__action/))
    expect(actionDeclarations).toMatch(/align-items:\s*center/)

    const textRules = rulesFor(/__text/)
    const reserves = textRules.map(rule => maximumOf(rule.declarations, /^padding-right$/)).filter(value => Number.isFinite(value))
    expect(reserves).toContain(40)
  })

  it('TC-13: shows the 18px eye 13px from the right edge for a password', () => {
    const wrapper = mount(Input, { props: { modelValue: '', type: 'password' } })
    const eye = wrapper.find('.input__eye')

    expect(eye.find('svg').attributes('width')).toBeUndefined()
    const eyeDeclarations = declarationsMap(declarationsOf(rulesFor(/__eye/)))
    expect(eyeDeclarations.get('width')).toBe('var(--icon-size)')
    expect(eyeDeclarations.get('height')).toBe('var(--icon-size)')
    expect(colorsScss).toMatch(/--icon-size:\s*18px/)
    expect(pxOf(eyeDeclarations.get('right') ?? '')).toBe(13)
  })

  it('TC-13: shows the 8px stepper arrows in a 16px area for a number', () => {
    const wrapper = mount(Input, { props: { modelValue: 1, type: 'number' } })

    expect(wrapper.findAll('.input__step')).toHaveLength(2)
    expect(colorsScss).toMatch(/--number-stepper-width:\s*var\(--space-16\)/)
    const chevron = mixinsScss.match(/@mixin number-field-chevron[\s\S]*?\n\}/)?.[0] ?? ''
    expect(chevron).toMatch(/width:\s*var\(--space-8\)/)
    expect(chevron).toMatch(/height:\s*var\(--space-8\)/)
  })
})
