import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import SettingsRow from '../SettingsRow.vue'
import SettingsInfoRow from '../SettingsInfoRow.vue'
import PathPicker from '../PathPicker.vue'

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
const rowSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/settings/SettingsRow.vue'), 'utf-8')

const blockContent = (source: string, selector: string): string => {
  const start = source.indexOf(`${selector} {`)
  if (start < 0) throw new Error(`Блок ${selector} не найден`)
  const open = source.indexOf('{', start)
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1
    if (source[index] === '}') depth -= 1
    if (depth === 0) return source.slice(open + 1, index)
  }
  throw new Error(`Блок ${selector} не закрыт`)
}

const ownDeclarations = (source: string, selector: string): string => {
  let depth = 0
  let declarations = ''
  for (const char of blockContent(source, selector)) {
    if (char === '{') depth += 1
    if (char === '}') depth -= 1
    if (depth === 0 && char !== '}') declarations += char
  }
  return declarations
}

const mountRow = (props: Record<string, unknown> = {}, slots: Record<string, string> = {}) =>
  mount(SettingsRow, {
    props: { label: 'Путь установки', ...props },
    slots,
  })

const mountRowScoped = (props: Record<string, unknown> = {}) =>
  mount(SettingsRow, {
    props: { label: 'Путь установки', ...props },
    slots: {
      default: '<template #default="slotProps"><input class="slot-input" :aria-labelledby="slotProps.labelId" /></template>',
    },
  })

const rowClasses = (props: Record<string, unknown> = {}): string[] => {
  const wrapper = mountRow(props)
  const classes = wrapper.get('.settings-row').classes()
  wrapper.unmount()
  return classes
}

const isBefore = (first: Element, second: Element): boolean =>
  Boolean(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING)

describe('SettingsRow', () => {
  it('renders the label in the text column and the control in the right column', () => {
    const wrapper = mountRow(
      { hint: 'Папка с игрой' },
      { default: '<button class="control-probe" type="button">Обзор</button>' },
    )

    const text = wrapper.get('.settings-row__text')
    const control = wrapper.get('.settings-row__control')

    expect(text.get('.settings-row__label').text()).toBe('Путь установки')
    expect(text.get('.settings-row__hint').text()).toBe('Папка с игрой')
    expect(control.get('.control-probe').text()).toBe('Обзор')
    expect(isBefore(text.element, control.element)).toBe(true)

    wrapper.unmount()
  })

  it('gives the control column a minimum width of 300 through the shared token', () => {
    expect(colorsSource).toMatch(/--settings-control-width:\s*300px;/)
    expect(ownDeclarations(rowSource, '.settings-row')).toContain(
      'grid-template-columns: minmax(0, 1fr) minmax(var(--settings-control-width), auto)',
    )
  })

  it('keeps the row height at 56 through the height token', () => {
    expect(colorsSource).toMatch(/--settings-row-height:\s*56px;/)
    expect(ownDeclarations(rowSource, '.settings-row')).toContain('min-height: var(--settings-row-height)')
  })

  it('keeps the text column shrinkable so the label wraps instead of pushing the control', () => {
    const text = ownDeclarations(rowSource, '&__text')

    expect(text).toContain('min-width: 0')
    expect(text).not.toContain('white-space: nowrap')
  })

  it('marks each kind and takes its height from the matching token', () => {
    expect(colorsSource).toMatch(/--settings-row-height-slider:\s*84px;/)
    expect(colorsSource).toMatch(/--settings-row-height-info:\s*44px;/)
    expect(rowSource).toContain('var(--settings-row-height-slider)')
    expect(rowSource).toContain('var(--settings-row-height-info)')

    expect(rowClasses()).toContain('settings-row--line')
    expect(rowClasses({ kind: 'slider' })).toContain('settings-row--slider')
    expect(rowClasses({ kind: 'info', value: '1.20.1' })).toContain('settings-row--info')
  })

  it('widens the control column for the wide row through the wide width token', () => {
    expect(colorsSource).toMatch(/--settings-control-width-wide:\s*460px;/)
    expect(rowClasses({ wide: true })).toContain('settings-row--wide')
    expect(ownDeclarations(rowSource, '&--wide')).toContain(
      'minmax(var(--settings-control-width), var(--settings-control-width-wide))',
    )
  })

  it('keeps the info row in the same two-column grid', () => {
    const wrapper = mountRow({ kind: 'info', value: '1.20.1' })

    expect(wrapper.find('.settings-row__text').exists()).toBe(true)
    expect(wrapper.find('.settings-row__control, .settings-row__value').exists()).toBe(true)
    expect(ownDeclarations(rowSource, '&--info')).not.toContain('grid-template-columns')

    wrapper.unmount()
  })

  it('renders the value on the right of the info row instead of the control slot', () => {
    const wrapper = mountRow({ kind: 'info', value: '1.20.1' }, { default: '<span class="control-probe" />' })

    expect(wrapper.get('.settings-row__value').text()).toBe('1.20.1')
    expect(wrapper.find('.control-probe').exists()).toBe(false)

    wrapper.unmount()
  })

  it('puts the copy field and the copy button into the control column', () => {
    const wrapper = mountRow(
      { label: 'Путь к логам' },
      {
        default: '<input class="copy-field" readonly />',
        copy: '<button class="copy-button" type="button">Копировать</button>',
      },
    )

    const control = wrapper.get('.settings-row__control')
    expect(control.find('.copy-field').exists()).toBe(true)
    expect(control.find('.copy-button').exists()).toBe(true)
    expect(wrapper.get('.settings-row__text').find('.copy-button').exists()).toBe(false)
    expect(rowSource).not.toContain('position: absolute')

    wrapper.unmount()
  })

  it('hands the label id to the control slot so a switch can be named by the row label', () => {
    const wrapper = mountRowScoped()
    const label = wrapper.get('.settings-row__label')
    const input = wrapper.get('.slot-input')

    expect(label.attributes('id')).toBeTruthy()
    expect(input.attributes('aria-labelledby')).toBe(label.attributes('id'))
    expect(wrapper.get('.settings-row__control').attributes('aria-labelledby')).toBeUndefined()

    wrapper.unmount()
  })
})

describe('SettingsRow consumers', () => {
  it('keeps the SettingsInfoRow markup inside the shared row grid', () => {
    const wrapper = mount(SettingsInfoRow, { props: { label: 'Версия Minecraft', value: '1.20.1' } })
    const info = wrapper.get('.settings-info-row')

    const inSharedRow = info.element.closest('.settings-row') !== null || info.find('.settings-row').exists()
    expect(inSharedRow).toBe(true)
    expect(info.text()).toContain('Версия Minecraft')
    expect(info.text()).toContain('1.20.1')

    wrapper.unmount()
  })

  it('keeps the PathPicker markup inside the shared row grid and emits browse', async () => {
    const wrapper = mount(PathPicker, {
      props: {
        label: 'Путь к Java',
        modelValue: '/usr/lib/jvm/java-21/bin/java',
        placeholder: 'Выберите путь',
        hint: 'Используется для запуска игры',
      },
    })

    const picker = wrapper.get('.path-picker')
    const inSharedRow = picker.element.closest('.settings-row') !== null || picker.find('.settings-row').exists()
    expect(inSharedRow).toBe(true)
    expect(picker.get('.settings-row__control').find('.path-picker__browse-btn').exists()).toBe(true)
    expect(picker.text()).toContain('Путь к Java')
    expect(picker.text()).toContain('Используется для запуска игры')
    expect(picker.find('.eyebrow').exists()).toBe(false)

    await picker.get('.path-picker__browse-btn').trigger('click')

    expect(wrapper.emitted('browse')).toHaveLength(1)

    wrapper.unmount()
  })
})
