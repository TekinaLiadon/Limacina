import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import LauncherBehavior from '../LauncherBehavior.vue'
import { saveAnimationsEnabled } from '@/06-shared/api'
import type { LauncherBehaviorForm } from '@/05-entities'
import type { LauncherConfig } from '@/06-shared'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  saveAnimationsEnabled: vi.fn(),
}))

const SPEED_LIMIT_ERROR = 'Ограничение скорости: целое число от 1 до 10000000 КБ/с'

const makeForm = (overrides: Partial<LauncherBehaviorForm> = {}): LauncherBehaviorForm => ({
  discordActivity: true,
  autoUpdate: true,
  keepOldConfigs: false,
  startWithSystem: false,
  closeAfterLaunch: false,
  minimizeToTray: false,
  systemNotifications: true,
  debugMode: false,
  downloadSpeedLimit: null,
  ...overrides,
})

const mountBehavior = (form: LauncherBehaviorForm, speedLimitError = '') =>
  mount(LauncherBehavior, { props: { form, speedLimitError } })

const lastForm = (wrapper: VueWrapper): LauncherBehaviorForm | undefined => {
  const emissions = wrapper.emitted('update:form')
  return emissions?.[emissions.length - 1]?.[0] as LauncherBehaviorForm | undefined
}

const sectionByTitle = (wrapper: VueWrapper, title: string): DOMWrapper<Element> => {
  const section = wrapper
    .findAll('.settings-section')
    .find((item) => item.get('.settings-section__title').text() === title)
  if (!section) throw new Error(`Карточка «${title}» не найдена`)
  return section
}

const checkboxFor = (root: VueWrapper | DOMWrapper<Element>, label: string): DOMWrapper<HTMLInputElement> => {
  const input = root.findAll('input[type="checkbox"]').find((item) => {
    const container =
      item.element.closest('.settings-row') ?? item.element.closest('label.checkbox')
    return container?.textContent?.includes(label) ?? false
  })
  if (!input) throw new Error(`Переключатель «${label}» не найден`)
  return input as DOMWrapper<HTMLInputElement>
}

const isChecked = (input: DOMWrapper<HTMLInputElement>): boolean => input.element.checked

describe('LauncherBehavior', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
    vi.mocked(saveAnimationsEnabled).mockReset()
    vi.mocked(saveAnimationsEnabled).mockResolvedValue({ launcherPath: '/launcher' } as LauncherConfig)
  })

  it('writes the typed download speed limit into the form as a number', async () => {
    const wrapper = mountBehavior(makeForm())

    await wrapper.find('input[type="number"]').setValue('256')

    expect(lastForm(wrapper)?.downloadSpeedLimit).toBe(256)
    wrapper.unmount()
  })

  it('clears the download speed limit to null', async () => {
    const wrapper = mountBehavior(makeForm({ downloadSpeedLimit: 256 }))

    await wrapper.find('input[type="number"]').setValue('')

    expect(lastForm(wrapper)?.downloadSpeedLimit).toBeNull()
    wrapper.unmount()
  })

  it('keeps a fractional limit in the form for the save validation', async () => {
    const wrapper = mountBehavior(makeForm())

    await wrapper.find('input[type="number"]').setValue('12.5')

    expect(lastForm(wrapper)?.downloadSpeedLimit).toBe(12.5)
    wrapper.unmount()
  })

  it('shows the speed limit error under the field and marks the field invalid', () => {
    const wrapper = mountBehavior(makeForm({ downloadSpeedLimit: 12.5 }), SPEED_LIMIT_ERROR)

    expect(wrapper.text()).toContain(SPEED_LIMIT_ERROR)
    expect(wrapper.get('input[type="number"]').attributes('aria-invalid')).toBe('true')
    wrapper.unmount()
  })

  it('hides the speed limit error for a valid limit', () => {
    const wrapper = mountBehavior(makeForm({ downloadSpeedLimit: 256 }))

    expect(wrapper.text()).not.toContain(SPEED_LIMIT_ERROR)
    expect(wrapper.get('input[type="number"]').attributes('aria-invalid')).toBeUndefined()
    wrapper.unmount()
  })

  it('renders the start and close card with three switches taken from the form', async () => {
    const wrapper = mountBehavior(makeForm({ startWithSystem: true }))
    const section = sectionByTitle(wrapper, 'Запуск и закрытие')

    expect(section.findAll('.settings-row')).toHaveLength(3)
    expect(isChecked(checkboxFor(section, 'Запускать лаунчер при старте системы'))).toBe(true)
    expect(isChecked(checkboxFor(section, 'Закрывать лаунчер после запуска игры'))).toBe(false)
    expect(isChecked(checkboxFor(section, 'Сворачивать в трей при закрытии'))).toBe(false)

    await checkboxFor(section, 'Закрывать лаунчер после запуска игры').setValue(true)

    expect(lastForm(wrapper)?.closeAfterLaunch).toBe(true)
    wrapper.unmount()
  })

  it('renders the notifications card with two switches', () => {
    const wrapper = mountBehavior(makeForm())
    const section = sectionByTitle(wrapper, 'Уведомления')

    expect(section.findAll('.settings-row')).toHaveLength(2)
    expect(isChecked(checkboxFor(section, 'Системные уведомления при свёрнутом лаунчере'))).toBe(true)
    expect(isChecked(checkboxFor(section, 'Показывать статус в Discord'))).toBe(true)

    wrapper.unmount()
  })

  it('renders the advanced card with the configs, debug and animations rows', async () => {
    const wrapper = mountBehavior(makeForm())
    const section = sectionByTitle(wrapper, 'Продвинутое')

    expect(section.findAll('.settings-row')).toHaveLength(3)
    expect(section.text()).toContain('Сохранять старые конфиги Minecraft')
    expect(section.text()).toContain('Показывать страницу отладки')
    expect(section.text()).toContain('Анимации интерфейса')
    expect(isChecked(checkboxFor(section, 'Сохранять старые конфиги Minecraft'))).toBe(false)
    expect(isChecked(checkboxFor(section, 'Показывать страницу отладки'))).toBe(false)

    await checkboxFor(section, 'Анимации интерфейса').setValue(false)
    await flushPromises()

    expect(saveAnimationsEnabled).toHaveBeenCalledWith(false)

    wrapper.unmount()
  })

  it('renders the download card with the speed field above the auto update switch', () => {
    const wrapper = mountBehavior(makeForm())
    const section = sectionByTitle(wrapper, 'Загрузка и обновление')
    const rows = section.findAll('.settings-row')

    const speedIndex = rows.findIndex((item) => item.find('input[type="number"]').exists())
    const autoUpdateIndex = rows.findIndex((item) =>
      item.text().includes('Обновлять лаунчер автоматически'),
    )

    expect(speedIndex).toBeGreaterThanOrEqual(0)
    expect(autoUpdateIndex).toBeGreaterThanOrEqual(0)
    expect(speedIndex).toBeLessThan(autoUpdateIndex)
    expect(section.text()).toContain('Ограничение скорости скачивания (КБ/с)')
    expect(section.get('input[type="number"]').attributes('placeholder')).toBe('Без ограничений')
    expect(isChecked(checkboxFor(section, 'Обновлять лаунчер автоматически'))).toBe(true)

    wrapper.unmount()
  })

  it('names every switch and the speed field by its row label', () => {
    const wrapper = mountBehavior(makeForm())
    const rows = wrapper.findAll('.settings-row')

    expect(rows.length).toBeGreaterThan(0)
    rows.forEach((row) => {
      const label = row.get('.settings-row__label')
      const control = row.get('input')
      expect(control.attributes('aria-labelledby')).toBe(label.attributes('id'))
    })

    wrapper.unmount()
  })
})
