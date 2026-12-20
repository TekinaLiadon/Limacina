import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import type { StepProgressItem } from '@/06-shared'
import LaunchProgressScene from '../LaunchProgressScene.vue'

type SceneProps = InstanceType<typeof LaunchProgressScene>['$props']

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
const sceneSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/LaunchProgressScene.vue'), 'utf-8')

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match?.[1]) throw new Error(`Токен ${name} не найден в colors.scss`)
  return match[1].trim()
}

const compiledStyle = (): string => {
  const style = sceneSource.slice(sceneSource.indexOf('<style'), sceneSource.indexOf('</style>'))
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

const plan = (
  total: number,
  done: number,
  active: number | null,
  activeExtra: Partial<StepProgressItem> = {},
): StepProgressItem[] =>
  Array.from({ length: total }, (_, index) => {
    const number = index + 1
    if (number <= done) return stepItem(number, 'done')
    if (number === active) return stepItem(number, 'active', { current: 6, total: 10, ...activeExtra })
    return stepItem(number, 'pending')
  })

const mountScene = (overrides: Partial<SceneProps> = {}) =>
  mount(LaunchProgressScene, {
    attachTo: document.body,
    props: {
      progress: 0,
      steps: [],
      isCancelPending: false,
      isInterrupted: false,
      ...overrides,
    },
  })

type SceneWrapper = ReturnType<typeof mountScene>

const rowAt = (wrapper: SceneWrapper, index: number) => {
  const row = wrapper.findAll('.launch-progress-scene__step-row')[index]
  if (!row) throw new Error(`Нет строки шага ${index}`)
  return row
}

describe('LaunchProgressScene', () => {
  it('TC-3: shows the preparing title, the full step name and the mono log line with the last detail', () => {
    const wrapper = mountScene({
      progress: 46,
      steps: plan(10, 4, 5, { label: 'Синхронизация обязательных папок', detail: 'sodium-fabric 0.6.9' }),
    })

    expect(wrapper.get('.launch-progress-scene__title').text()).toBe('Подготовка запуска')
    expect(wrapper.get('.launch-progress-scene__step').text()).toBe('Синхронизация обязательных папок')
    expect(wrapper.get('.launch-progress-scene__log').text()).toBe('sodium-fabric 0.6.9')

    const css = compiledStyle()
    const title = ruleBody(css, '.launch-progress-scene__title')
    expect(declaration(title, 'font-family')).toBe('var(--font-display)')
    expect(declaration(title, 'font-size')).toBe('var(--text-title)')
    expect(declaration(title, 'line-height')).toBe('var(--leading-title)')

    const step = ruleBody(css, '.launch-progress-scene__step')
    expect(declaration(step, 'font-size')).toBe('var(--text-body-sm)')
    expect(declaration(step, 'line-height')).toBe('var(--leading-body-sm)')
    expect(declaration(ruleBody(css, '.launch-progress-scene__info'), 'max-width')).toBe(
      'calc(var(--launch-step-text-max-width) + var(--space-20))',
    )

    expect(declaration(ruleBody(css, '.launch-progress-scene__log'), 'font-family')).toBe('var(--font-mono)')

    wrapper.unmount()
  })

  it('TC-3: hides the log line when the step has no detail', () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    expect(wrapper.find('.launch-progress-scene__log').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the download count of the active step in the info and in its row', () => {
    const wrapper = mountScene({
      progress: 46,
      steps: plan(10, 4, 5, { label: 'Синхронизация обязательных папок', current: 3, total: 10 }),
    })

    expect(wrapper.get('.launch-progress-scene__progress').text()).toBe('3 из 10')
    const current = wrapper.get('.launch-progress-scene__step-row--current')
    expect(current.get('.launch-progress-scene__step-progress').text()).toBe('3 из 10')
    for (const row of wrapper.findAll('.launch-progress-scene__step-row:not(.launch-progress-scene__step-row--current)')) {
      expect(row.find('.launch-progress-scene__step-progress').exists()).toBe(false)
    }

    wrapper.unmount()
  })

  it('hides the download count when the active step has no total', () => {
    const wrapper = mountScene({
      progress: 46,
      steps: plan(10, 4, 5, { current: 0, total: 0 }),
    })

    expect(wrapper.find('.launch-progress-scene__progress').exists()).toBe(false)
    expect(wrapper.find('.launch-progress-scene__step-progress').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-4: reads Запуск игры and shows the window hint when the last plan step is active', () => {
    const wrapper = mountScene({ progress: 96, steps: plan(10, 9, 10) })

    expect(wrapper.get('.launch-progress-scene__title').text()).toBe('Запуск игры')
    expect(wrapper.get('.launch-progress-scene__hint').text()).toBe('Игра запускается, окно откроется автоматически')

    wrapper.unmount()
  })

  it('TC-4: keeps the preparing title and hides the window hint while a middle step is active', () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    expect(wrapper.get('.launch-progress-scene__title').text()).toBe('Подготовка запуска')
    const hints = wrapper.findAll('.launch-progress-scene__hint')
    expect(hints).toHaveLength(0)

    wrapper.unmount()
  })

  it('TC-5: anchors the secondary 40px cancel button at 224 from the banner top and emits cancel', async () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    const cancel = wrapper.get('.launch-progress-scene__cancel')
    expect(cancel.element.tagName).toBe('BUTTON')
    expect(cancel.classes()).toContain('btn-secondary')
    expect(cancel.classes()).not.toContain('btn-lg')
    expect(cancel.classes()).not.toContain('btn-sm')

    await cancel.trigger('click')
    expect(wrapper.emitted('cancel')).toHaveLength(1)

    const css = compiledStyle()
    const body = ruleBody(css, '.launch-progress-scene__cancel')
    expect(declaration(body, 'position')).toBe('absolute')
    expect(resolveLength(declaration(body, 'top'))).toBe(224)

    wrapper.unmount()
  })

  it('TC-6: shows the seven-row window from the current step with the current step ringed in accent and the rest in border-strong', () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    const rows = wrapper.findAll('.launch-progress-scene__step-row')
    expect(rows).toHaveLength(6)
    expect(rowAt(wrapper, 0).text()).toContain('Шаг 05')
    expect(rowAt(wrapper, 5).text()).toContain('Шаг 10')
    expect(wrapper.text()).not.toContain('Шаг 04')
    expect(wrapper.text()).not.toContain('Шаг 03')

    const current = wrapper.findAll('.launch-progress-scene__step-row--current')
    expect(current).toHaveLength(1)
    expect(current[0]?.text()).toContain('Шаг 05')
    expect(current[0]?.find('.launch-progress-scene__step-node--current').exists()).toBe(true)
    expect(current[0]?.find('.launch-progress-scene__step-dot').exists()).toBe(true)

    for (const row of rows.filter((item) => !item.classes().includes('launch-progress-scene__step-row--current'))) {
      expect(row.find('.launch-progress-scene__step-node--pending').exists()).toBe(true)
    }

    const css = compiledStyle()
    const row = ruleBody(css, '.launch-progress-scene__step-row')
    expect(resolveLength(declaration(row, 'min-height'))).toBe(28)
    expect(resolveLength(declaration(row, 'padding-top'))).toBe(4)
    expect(resolveLength(declaration(ruleBody(css, '.launch-progress-scene__step-node--current'), 'width'))).toBe(18)
    expect(resolveLength(declaration(ruleBody(css, '.launch-progress-scene__step-node--pending'), 'width'))).toBe(16)
    expect(resolveLength(declaration(ruleBody(css, '.launch-progress-scene__step-dot'), 'width'))).toBe(6)

    wrapper.unmount()
  })

  it('TC-6: keeps the short plan window inside the column without pass steps', () => {
    const wrapper = mountScene({ progress: 96, steps: plan(10, 9, 10) })

    const rows = wrapper.findAll('.launch-progress-scene__step-row')
    expect(rows).toHaveLength(1)
    expect(rows[0]?.text()).toContain('Шаг 10')

    wrapper.unmount()
  })

  it('TC-7: keeps the steps column in the DOM, hides it by the 800 container query and wraps the step name at 236', () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    expect(wrapper.find('.launch-progress-scene__steps').exists()).toBe(true)
    expect(wrapper.get('.launch-progress-scene__steps-title').text()).toBe('Шаги запуска')

    expect(tokenValue('--launch-steps-min-width')).toBe('800px')
    expect(tokenValue('--launch-step-text-max-width')).toBe('236px')

    const css = compiledStyle()
    expect(css).toMatch(/@container[^{]*min-width:\s*800px/)
    expect(css).toContain('container-type: inline-size')
    expect(resolveLength(declaration(ruleBody(css, '.launch-progress-scene__step'), 'max-width'))).toBe(236)

    wrapper.unmount()
  })

  it('TC-8: turns cancel into a busy unavailable control that reads Завершаем текущий шаг and keeps focus', async () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    const cancel = wrapper.get('.launch-progress-scene__cancel')
    ;(cancel.element as HTMLElement).focus()
    expect(document.activeElement).toBe(cancel.element)

    await wrapper.setProps({ isCancelPending: true })

    expect(cancel.text()).toBe('Завершаем текущий шаг')
    expect(cancel.attributes('aria-busy')).toBe('true')
    expect(cancel.attributes('aria-disabled')).toBe('true')
    expect(cancel.attributes('disabled')).toBeUndefined()
    expect(document.activeElement).toBe(cancel.element)

    await cancel.trigger('click')
    expect(wrapper.emitted('cancel')).toBeUndefined()

    wrapper.unmount()
  })

  it('TC-27: puts the current step name in a polite live region and keeps cancel a native keyboard button', async () => {
    const wrapper = mountScene({ progress: 46, steps: plan(10, 4, 5) })

    const live = wrapper.get('.launch-progress-scene__step')
    expect(live.attributes('aria-live')).toBe('polite')
    expect(live.text()).toBe('Шаг 05')

    const cancel = wrapper.get('.launch-progress-scene__cancel')
    expect(cancel.element.tagName).toBe('BUTTON')
    expect(cancel.attributes('type')).toBe('button')
    expect(cancel.attributes('disabled')).toBeUndefined()
    expect(cancel.attributes('tabindex')).toBeUndefined()

    await cancel.trigger('click')
    expect(wrapper.emitted('cancel')).toHaveLength(1)

    const dial = wrapper.get('.launch-dial')
    expect(dial.attributes('aria-label')).toContain('46%')
    expect(dial.attributes('aria-label')).toContain('4 из 10')

    wrapper.unmount()
  })
})
