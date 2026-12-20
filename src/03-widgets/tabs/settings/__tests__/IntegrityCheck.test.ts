import { afterEach, describe, expect, it } from 'vitest'
import { mount, DOMWrapper } from '@vue/test-utils'
import type {
  IntegrityReport,
  StepProgressItem,
} from '@/06-shared'
import IntegrityCheck from '../IntegrityCheck.vue'

type Scope = { findAll: (selector: string) => DOMWrapper<Element>[] }

const makeStep = (key: string, label: string, status: StepProgressItem['status']): StepProgressItem => ({
  key,
  label,
  status,
  skipped: false,
  untracked: false,
  current: 0,
  total: 0,
  detail: '',
  error: '',
  shownAt: 0,
})

const makeReport = (overrides: Partial<IntegrityReport> = {}): IntegrityReport => ({
  total: 10,
  broken: 2,
  repaired: 2,
  missing: 0,
  failed: [],
  ...overrides,
})

const baseProps = {
  isChecking: false,
  isCheckingNow: false,
  isPopupHidden: false,
  steps: [] as StepProgressItem[],
  progress: 0,
  report: null as IntegrityReport | null,
  errorMessage: '',
  hasErrors: false,
  isClean: false,
  resultText: '',
}

const mountCheck = (overrides: Partial<typeof baseProps> = {}) =>
  mount(IntegrityCheck, {
    props: { ...baseProps, ...overrides },
    attachTo: document.body,
  })

const popup = (): DOMWrapper<Element> => {
  const panel = document.body.querySelector('.integrity-popup')
  if (panel === null) throw new Error('Окно проверки целостности не найдено')
  return new DOMWrapper(panel)
}

const buttonByText = (scope: Scope, text: string): DOMWrapper<Element> => {
  const button = scope.findAll('button').find((item) => item.text().includes(text))
  if (button === undefined) throw new Error(`Кнопка «${text}» не найдена`)
  return button
}

afterEach((): void => {
  document.body.innerHTML = ''
})

describe('IntegrityCheck: строка обслуживания', () => {
  it('TC-12: строка целостности запускает проверку кнопкой Проверить', async () => {
    const wrapper = mountCheck({ isPopupHidden: true })

    await buttonByText(wrapper, 'Проверить').trigger('click')

    expect(wrapper.emitted('check')).toHaveLength(1)
    wrapper.unmount()
  })
})

describe('IntegrityCheck: окно проверки', () => {
  it('TC-12: во время проверки окно показывает полосу прогресса и шаги с состоянием каждого', () => {
    const wrapper = mountCheck({
      isChecking: true,
      isCheckingNow: true,
      progress: 42,
      steps: [
        makeStep('mc.manifest', 'Манифест Minecraft', 'done'),
        makeStep('mc.jar', 'Клиент игры', 'active'),
        makeStep('mc.assets', 'Ресурсы игры', 'pending'),
      ],
    })

    const panel = popup()
    expect(panel.attributes('role')).toBe('dialog')
    const heading = panel.get('.popup-shell__title')
    expect(heading.text()).toBe('Проверка целостности файлов')
    expect(panel.attributes('aria-labelledby')).toBe(heading.attributes('id'))
    expect(panel.attributes('aria-label')).toBeUndefined()

    const progress = panel.find('.progress-bar')
    expect(progress.exists()).toBe(true)
    expect(progress.attributes('aria-label')).not.toBe('')
    expect(progress.attributes('aria-valuenow')).toBe('42')

    const text = panel.text()
    expect(text).toContain('Манифест Minecraft')
    expect(text).toContain('Клиент игры')
    expect(text).toContain('Ресурсы игры')
    expect(panel.find('.step-progress__item--done').exists()).toBe(true)
    expect(panel.find('.step-progress__item--active').exists()).toBe(true)
    expect(panel.find('.step-progress__item--pending').exists()).toBe(true)

    wrapper.unmount()
  })

  it('TC-12: по завершении показывает итог с числами и кнопки повтора и закрытия', async () => {
    const wrapper = mountCheck({
      report: makeReport(),
      hasErrors: false,
      isClean: false,
      resultText: 'проверено: 10, повреждено: 2, восстановлено: 2',
    })

    const panel = popup()
    expect(panel.text()).toContain('Файлы восстановлены')
    expect(panel.text()).toContain('проверено: 10')
    expect(panel.text()).toContain('восстановлено: 2')

    await buttonByText(panel, 'Проверить снова').trigger('click')
    await buttonByText(panel, 'Закрыть').trigger('click')

    expect(wrapper.emitted('check')).toHaveLength(1)
    expect(wrapper.emitted('close')).toHaveLength(1)
    wrapper.unmount()
  })

  it('TC-12: чистый报告 показывает Все файлы в порядке', () => {
    const wrapper = mountCheck({
      report: makeReport({ broken: 0, repaired: 0 }),
      isClean: true,
      resultText: 'проверено: 10',
    })

    expect(popup().text()).toContain('Все файлы в порядке')
    wrapper.unmount()
  })

  it('TC-13: ошибка проверки показывает список неудачных файлов и строку с числом', async () => {
    const wrapper = mountCheck({
      errorMessage: 'network down',
      hasErrors: true,
      report: makeReport({ failed: ['assets/objects/a1', 'libraries/b2.jar'] }),
    })

    const panel = popup()
    const alert = panel.find('[role="alert"]')
    expect(alert.exists()).toBe(true)
    expect(alert.text()).toContain('network down')
    expect(panel.text()).toContain('Не удалось восстановить файлы: 2')
    expect(panel.text()).toContain('assets/objects/a1')
    expect(panel.text()).toContain('libraries/b2.jar')

    await buttonByText(panel, 'Проверить снова').trigger('click')
    await buttonByText(panel, 'Закрыть').trigger('click')

    expect(wrapper.emitted('check')).toHaveLength(1)
    expect(wrapper.emitted('close')).toHaveLength(1)
    wrapper.unmount()
  })
})
