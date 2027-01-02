import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import SettingsSaveBar from '../SettingsSaveBar.vue'

const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/settings/SettingsSaveBar.vue'), 'utf-8')
const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match?.[1]) throw new Error(`Токен ${name} не найден в colors.scss`)
  return match[1].trim()
}

const compiledStyle = (): string => {
  const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
  const scss = style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/')
  return compileString(scss, { loadPaths: [process.cwd()] }).css
}

const ruleBody = (css: string, selector: string): string => {
  const bodies: string[] = []
  let from = 0
  while (from < css.length) {
    const start = css.indexOf(`${selector} {`, from)
    if (start < 0) break
    const open = css.indexOf('{', start)
    let depth = 0
    let end = -1
    for (let index = open; index < css.length; index += 1) {
      if (css[index] === '{') depth += 1
      if (css[index] === '}') {
        depth -= 1
        if (depth === 0) {
          end = index
          break
        }
      }
    }
    if (end < 0) throw new Error(`Правило ${selector} не закрыто`)
    bodies.push(css.slice(open + 1, end))
    from = end + 1
  }
  if (bodies.length === 0) throw new Error(`Правило ${selector} не найдено в скомпилированных стилях`)
  return bodies.join('\n')
}

const declarations = (body: string): string => body.split('{')[0] ?? ''

const declaration = (body: string, property: string): string => {
  const match = declarations(body).match(new RegExp(`(?:^|;|\\s)${property}:\\s*([^;]+);`))
  if (!match?.[1]) throw new Error(`Свойство ${property} не объявлено`)
  return match[1].trim()
}

const resolveLength = (expression: string): number => {
  const substituted = expression.replace(/var\((--[\w-]+)\)/g, (_, name: string) => tokenValue(name))
  const { css } = compileString(`.probe { width: ${substituted}; }`)
  const match = css.match(/width:\s*(-?\d+(?:\.\d+)?)(px)?/)
  if (!match?.[1]) throw new Error(`Длину ${expression} не удалось свести к пикселям`)
  return Number(match[1])
}

interface SaveBarProps {
  isSaving?: boolean
  isDirty?: boolean
  isBlocked?: boolean
  isLoading?: boolean
}

const mountBar = (props: SaveBarProps = { isDirty: true }) =>
  mount(SettingsSaveBar, {
    props: { isSaving: false, isDirty: true, ...props },
  })

describe('SettingsSaveBar', () => {
  it('keeps the panel out of the markup while the form is clean', () => {
    const wrapper = mountBar({ isDirty: false })

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the unsaved hint and the save button as soon as the form is dirty', () => {
    const wrapper = mountBar({ isDirty: true })

    expect(wrapper.get('.settings-save-bar').text()).toContain('Есть несохранённые изменения')
    expect(wrapper.get('.settings-save-bar__btn').text()).toContain('Сохранить')

    wrapper.unmount()
  })

  it('paints the hint in the secondary login text', () => {
    expect(compiledStyle()).toContain('var(--login-text-secondary)')
  })

  it('sticks to the bottom with a 16 offset and spans the sheet content width', () => {
    const body = ruleBody(compiledStyle(), '.settings-save-bar')

    expect(declaration(body, 'position')).toBe('sticky')
    expect(resolveLength(declaration(body, 'bottom'))).toBe(16)
    expect(declaration(body, 'width')).toBe('100%')
  })

  it('is a 72 card on the card surface with the large radius, the subtle ring and the raised shadow', () => {
    const body = ruleBody(compiledStyle(), '.settings-save-bar')
    const height = declarations(body).match(/(?:min-)?height:\s*([^;]+);/)?.[1]

    expect(height ? resolveLength(height) : null).toBe(72)
    expect(body).toContain('var(--surface-card)')
    expect(body).toContain('var(--radius-card-lg)')
    expect(body).toContain('var(--border-subtle)')
    expect(body).toContain('var(--elevation-raised)')
  })

  it('leaves the save button on the default primary variant instead of repainting it', () => {
    const css = compiledStyle()
    const wrapper = mountBar({ isDirty: true })
    const classes = wrapper.get('.settings-save-bar__btn').classes()

    expect(classes).toContain('btn-lg')
    expect(classes.filter((name) => name.startsWith('btn-'))).toEqual(['btn-lg'])
    expect(css).not.toContain('.settings-save-bar__btn:hover')
    expect(declarations(ruleBody(css, '.settings-save-bar__btn'))).not.toMatch(
      /(?:^|;|\s)(?:background|color|box-shadow|filter):/,
    )

    wrapper.unmount()
  })

  it('keeps the save button 48 high and at least 220 wide', () => {
    const body = ruleBody(compiledStyle(), '.settings-save-bar__btn')
    const wrapper = mountBar({ isDirty: true })

    expect(wrapper.get('.settings-save-bar__btn').classes()).toContain('btn-lg')
    expect(declaration(body, 'min-width')).toBe('var(--settings-save-btn-min-width)')
    expect(tokenValue('--settings-save-btn-min-width')).toBe('220px')
    expect(tokenValue('--control-height-lg')).toBe('48px')

    wrapper.unmount()
  })

  it('is a plain region, not a dialog or an alert', () => {
    const wrapper = mountBar({ isDirty: true })
    const panel = wrapper.get('.settings-save-bar')

    expect(panel.attributes('role')).toBeUndefined()
    expect(panel.attributes('aria-live')).toBeUndefined()

    wrapper.unmount()
  })

  it('drops the panel again when saving returns the form to clean and keeps it hidden', async () => {
    const wrapper = mountBar({ isDirty: true })

    await wrapper.get('.settings-save-bar__btn').trigger('click')
    expect(wrapper.emitted('save')).toHaveLength(1)

    await wrapper.setProps({ isDirty: false })
    await nextTick()
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    await nextTick()
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    wrapper.unmount()
  })

  it('locks the save button while saving and ignores a repeated click', async () => {
    const wrapper = mountBar({ isDirty: true })

    await wrapper.get('.settings-save-bar__btn').trigger('click')
    expect(wrapper.emitted('save')).toHaveLength(1)

    await wrapper.setProps({ isSaving: true })
    const button = wrapper.get('.settings-save-bar__btn')
    expect(button.attributes('disabled')).toBeDefined()
    expect(button.attributes('aria-busy')).toBe('true')
    expect(button.classes()).toContain('loading')

    await button.trigger('click')
    expect(wrapper.emitted('save')).toHaveLength(1)

    wrapper.unmount()
  })

  it('locks the save button while the page is loading', () => {
    const wrapper = mountBar({ isDirty: true, isLoading: true })
    const button = wrapper.get('.settings-save-bar__btn')

    expect(button.attributes('disabled')).toBeDefined()
    expect(button.attributes('aria-busy')).toBe('true')

    wrapper.unmount()
  })

  it('locks the save button while the load error is shown', () => {
    const wrapper = mountBar({ isDirty: true, isBlocked: true })

    expect(wrapper.get('.settings-save-bar__btn').attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })
})
