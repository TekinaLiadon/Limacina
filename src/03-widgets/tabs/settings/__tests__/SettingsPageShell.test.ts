import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import SettingsPageShell from '../SettingsPageShell.vue'

const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/settings/SettingsPageShell.vue'), 'utf-8')

const compiledStyle = (): string => {
  const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
  const scss = style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/')
  return compileString(scss, { loadPaths: [process.cwd()] }).css
}

const ruleBody = (css: string, selector: string): string => {
  const start = css.indexOf(`${selector} {`)
  if (start < 0) throw new Error(`Правило ${selector} не найдено в скомпилированных стилях`)
  const open = css.indexOf('{', start)
  let depth = 0
  for (let index = open; index < css.length; index += 1) {
    if (css[index] === '{') depth += 1
    if (css[index] === '}') {
      depth -= 1
      if (depth === 0) return css.slice(open + 1, index)
    }
  }
  throw new Error(`Правило ${selector} не закрыто`)
}

interface ShellProps {
  isLoading?: boolean
  loadError?: string
  isSaving?: boolean
  isDirty?: boolean
  title?: string
  subtitle?: string
}

const mountShell = (props: ShellProps = {}, slots: Record<string, string> = {}) =>
  mount(SettingsPageShell, {
    props: { isLoading: false, loadError: '', isSaving: false, isDirty: true, ...props },
    slots,
  })

describe('SettingsPageShell', () => {
  it('shows the save panel while the form is dirty and hides it once the form is clean', async () => {
    const wrapper = mountShell({ isDirty: true })

    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)

    await wrapper.setProps({ isDirty: false })
    await nextTick()

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    wrapper.unmount()
  })

  it('forwards the save action of the panel', async () => {
    const wrapper = mountShell({ isDirty: true })

    await wrapper.get('.settings-save-bar__btn').trigger('click')

    expect(wrapper.emitted('save')).toHaveLength(1)

    wrapper.unmount()
  })

  it('keeps the save-extra slot visible while the form is clean', () => {
    const wrapper = mountShell({ isDirty: false }, { 'save-extra': '<button class="save-extra-probe">Сохранить глобально</button>' })

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
    expect(wrapper.get('.save-extra-probe').text()).toBe('Сохранить глобально')

    wrapper.unmount()
  })

  it('keeps the save-extra slot outside the conditional panel', async () => {
    const wrapper = mountShell({ isDirty: true }, { 'save-extra': '<button class="save-extra-probe">Сохранить глобально</button>' })

    expect(wrapper.find('.settings-save-bar .save-extra-probe').exists()).toBe(false)
    expect(wrapper.find('.save-extra-probe').exists()).toBe(true)

    await wrapper.setProps({ isDirty: false })
    await nextTick()

    expect(wrapper.find('.save-extra-probe').exists()).toBe(true)

    wrapper.unmount()
  })

  it('shows the load error above the content with a retry action', async () => {
    const wrapper = mountShell(
      { loadError: 'Не удалось загрузить настройки' },
      { default: '<div class="content-probe">Поля</div>' },
    )

    const error = wrapper.get('.load-error-row')
    expect(error.text()).toContain('Не удалось загрузить настройки')
    expect(error.text()).toContain('Повторить')
    expect(error.attributes('role')).toBe('alert')
    expect(error.element.compareDocumentPosition(wrapper.get('.content-probe').element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    await wrapper.get('.load-error-row button').trigger('click')
    expect(wrapper.emitted('retry')).toHaveLength(1)

    wrapper.unmount()
  })

  it('blocks the save while the load error is shown', () => {
    const wrapper = mountShell({ isDirty: true, loadError: 'Не удалось загрузить настройки' })

    expect(wrapper.get('.settings-save-bar__btn').attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('renders nine skeleton lines in the settings grid instead of the content while loading', () => {
    const wrapper = mountShell({ isLoading: true }, { default: '<div class="content-probe">Поля</div>' })
    const loading = wrapper.get('.settings-page-shell__loading')

    expect(wrapper.findAll('.skeleton')).toHaveLength(9)
    expect(loading.attributes('aria-hidden')).toBe('true')
    expect(wrapper.find('.content-probe').exists()).toBe(false)

    const body = ruleBody(compiledStyle(), '.settings-page-shell__loading')
    expect(body).toMatch(/display:\s*grid/)
    expect(body).toMatch(/grid-template-columns/)

    wrapper.unmount()
  })

  it('uses the loading slot instead of the skeletons when it is given', () => {
    const wrapper = mountShell(
      { isLoading: true },
      { loading: '<div class="loading-probe">Секции</div>', default: '<div class="content-probe">Поля</div>' },
    )

    expect(wrapper.find('.loading-probe').exists()).toBe(true)
    expect(wrapper.findAll('.skeleton')).toHaveLength(0)
    expect(wrapper.find('.content-probe').exists()).toBe(false)

    wrapper.unmount()
  })

  it('renders the page title and subtitle only when the title is filled', () => {
    const wrapper = mountShell({ title: 'Проект', subtitle: 'Сборка Cordelia' })

    expect(wrapper.get('.settings-page-header').text()).toContain('Проект')
    expect(wrapper.get('.settings-page-header').text()).toContain('Сборка Cordelia')

    wrapper.unmount()
  })

  it('renders no page header without a title', () => {
    const wrapper = mountShell({ title: '', subtitle: 'Сборка Cordelia' })

    expect(wrapper.find('.settings-page-header').exists()).toBe(false)
    expect(wrapper.text()).not.toContain('Сборка Cordelia')

    wrapper.unmount()
  })

  it('puts the actions slot into the page header', () => {
    const wrapper = mountShell(
      { title: 'Проект' },
      { actions: '<button class="actions-probe">Импортировать</button>' },
    )

    expect(wrapper.get('.settings-page-header .actions-probe').text()).toBe('Импортировать')

    wrapper.unmount()
  })
})
