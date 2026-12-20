import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import LauncherPage from '../LauncherPage.vue'
import {
  useCoreStore,
  useNotificationStore,
} from '@/05-entities'
import {
  getAppInitData,
  getLauncherVersions,
  saveAnimationsEnabled,
  saveLauncherConfig,
  saveLauncherSettings,
} from '@/06-shared/api'
import {
  disableAutostart,
  enableAutostart,
  isAutostartEnabled,
  selectDirectory,
  type AppInitData,
  type LauncherConfig,
} from '@/06-shared'
import { makeLauncherConfig } from '@/test-support/fixtures'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  getAppInitData: vi.fn(),
  getLauncherVersions: vi.fn(),
  saveLauncherSettings: vi.fn(),
  saveLauncherConfig: vi.fn(),
  saveAnimationsEnabled: vi.fn(),
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  isAutostartEnabled: vi.fn(),
  enableAutostart: vi.fn(),
  disableAutostart: vi.fn(),
  selectDirectory: vi.fn(),
}))

const SPEED_LIMIT_ERROR = 'Ограничение скорости: целое число от 1 до 10000000 КБ/с'
const CHANGE_PATH_CONFIRM = 'Файлы игры, Java и профили останутся в прежней папке'

const TOGGLE_LABELS = [
  'Запускать лаунчер при старте системы',
  'Закрывать лаунчер после запуска игры',
  'Сворачивать в трей при закрытии',
  'Системные уведомления при свёрнутом лаунчере',
  'Показывать статус в Discord',
  'Обновлять лаунчер автоматически',
  'Сохранять старые конфиги Minecraft',
  'Показывать страницу отладки',
]

const PAYLOAD_KEYS = [
  'autoUpdate',
  'closeAfterLaunch',
  'debugMode',
  'discordActivity',
  'downloadSpeedLimit',
  'keepOldConfigs',
  'minimizeToTray',
  'startWithSystem',
  'systemNotifications',
]

const LAUNCHER_PAGE_CONFIG: Partial<LauncherConfig> = {
  launcherPath: '/launcher',
  keepOldConfigs: false,
  autoUpdate: true,
  systemNotifications: false,
  minimizeToTray: false,
  projectNames: ['Alpha'],
  currentProject: 'Alpha',
}

const makeAppInitData = (config: LauncherConfig): AppInitData => ({
  launcherName: 'Limacina',
  defaultParentPath: '/home',
  launcherConfig: config,
  version: '1.2.3',
  totalMemoryMb: 16384,
  offlineBuild: false,
  envProjectName: null,
})

const mountPage = async (): Promise<VueWrapper> => {
  const wrapper = mount(LauncherPage)
  await flushPromises()
  return wrapper
}

const sectionTitles = (wrapper: VueWrapper): string[] =>
  wrapper.findAll('.settings-section__title').map((item) => item.text())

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

const pathInput = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> =>
  sectionByTitle(wrapper, 'Расположение').get('input') as DOMWrapper<HTMLInputElement>

const browseButton = (wrapper: VueWrapper): Omit<DOMWrapper<Element>, 'exists'> => {
  const button = sectionByTitle(wrapper, 'Расположение')
    .findAll('button')
    .find((item) => item.text() === 'Обзор')
  if (!button) throw new Error('Кнопка «Обзор» не найдена')
  return button
}

const speedInput = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> =>
  wrapper.get('input[type="number"]') as DOMWrapper<HTMLInputElement>

const hasSpeedLimitError = (wrapper: VueWrapper): boolean =>
  wrapper.text().includes(SPEED_LIMIT_ERROR)

const saveButton = (wrapper: VueWrapper): Omit<DOMWrapper<Element>, 'exists'> =>
  wrapper.get('.settings-save-bar__btn')

describe('LauncherPage', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
    const core = useCoreStore()
    core.launcherConfig = makeLauncherConfig(LAUNCHER_PAGE_CONFIG)
    core.launcherName = 'Limacina'
    core.version = '1.2.3'
    core.offlineBuild = false
    vi.mocked(getAppInitData).mockReset()
    vi.mocked(getAppInitData).mockResolvedValue(makeAppInitData(makeLauncherConfig(LAUNCHER_PAGE_CONFIG)))
    vi.mocked(getLauncherVersions).mockReset()
    vi.mocked(getLauncherVersions).mockResolvedValue([{ version: '1.2.3' }, { version: '1.3.0' }])
    vi.mocked(saveLauncherSettings).mockReset()
    vi.mocked(saveLauncherSettings).mockResolvedValue(makeLauncherConfig(LAUNCHER_PAGE_CONFIG))
    vi.mocked(saveLauncherConfig).mockReset()
    vi.mocked(saveLauncherConfig).mockResolvedValue(makeLauncherConfig(LAUNCHER_PAGE_CONFIG))
    vi.mocked(saveAnimationsEnabled).mockReset()
    vi.mocked(saveAnimationsEnabled).mockResolvedValue(makeLauncherConfig(LAUNCHER_PAGE_CONFIG))
    vi.mocked(isAutostartEnabled).mockReset()
    vi.mocked(isAutostartEnabled).mockResolvedValue(false)
    vi.mocked(enableAutostart).mockReset()
    vi.mocked(enableAutostart).mockResolvedValue(undefined)
    vi.mocked(disableAutostart).mockReset()
    vi.mocked(disableAutostart).mockResolvedValue(undefined)
    vi.mocked(selectDirectory).mockReset()
  })

  afterEach(() => {
    document.body.innerHTML = ''
    localStorage.clear()
  })

  it('opens with the page title and subtitle and the six cards in the frame order', async () => {
    const wrapper = await mountPage()

    const header = wrapper.get('.settings-page-header')
    expect(header.get('.settings-page-header__title').text()).toBe('Лаунчер')
    expect(header.get('.settings-page-header__subtitle').text()).toBe(
      'Папка установки, поведение окна, загрузка и обновление',
    )
    expect(sectionTitles(wrapper)).toEqual([
      'Расположение',
      'Запуск и закрытие',
      'Уведомления',
      'Загрузка и обновление',
      'Продвинутое',
      'Обновление лаунчера',
    ])
    wrapper.findAll('.settings-section').forEach((section) => {
      expect(section.element.tagName).toBe('SECTION')
    })

    wrapper.unmount()
  })

  it('renders the launcher path row with its hint, the path field and the browse button', async () => {
    vi.mocked(selectDirectory).mockResolvedValue('/new/location')
    const wrapper = await mountPage()

    const row = sectionByTitle(wrapper, 'Расположение').get('.settings-row')
    expect(row.get('.settings-row__label').text()).toBe('Путь к лаунчеру')
    expect(row.get('.settings-row__hint').text()).toBe(
      'Профили, моды и настройки хранятся в этой папке',
    )
    expect((pathInput(wrapper).element as HTMLInputElement).value).toBe('/launcher')

    await browseButton(wrapper).trigger('click')
    await flushPromises()

    expect(selectDirectory).toHaveBeenCalledTimes(1)
    expect((pathInput(wrapper).element as HTMLInputElement).value).toBe('/new/location/Limacina')

    wrapper.unmount()
  })

  it('renders no launcher update card in an offline build', async () => {
    useCoreStore().offlineBuild = true
    const wrapper = await mountPage()

    expect(sectionTitles(wrapper)).not.toContain('Обновление лаунчера')
    expect(wrapper.find('.launcher-update').exists()).toBe(false)

    wrapper.unmount()
  })

  it('marks the form dirty on any toggle and clean again when it is reverted', async () => {
    const wrapper = await mountPage()

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    for (const label of TOGGLE_LABELS) {
      const initial = isChecked(checkboxFor(wrapper, label))
      await checkboxFor(wrapper, label).setValue(!initial)
      expect(wrapper.find('.settings-save-bar').exists()).toBe(true)
      await checkboxFor(wrapper, label).setValue(initial)
      expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
    }

    wrapper.unmount()
  })

  it('saves the edited form with the full field set and becomes clean again', async () => {
    const wrapper = await mountPage()

    await checkboxFor(wrapper, 'Показывать страницу отладки').setValue(true)
    const bar = wrapper.get('.settings-save-bar')
    expect(bar.text()).toContain('Есть несохранённые изменения')
    expect(saveButton(wrapper).text()).toBe('Сохранить')

    await saveButton(wrapper).trigger('click')
    await flushPromises()

    expect(saveLauncherSettings).toHaveBeenCalledTimes(1)
    const [call] = vi.mocked(saveLauncherSettings).mock.calls
    expect(call).toBeDefined()
    if (!call) return
    const [payload] = call
    expect(Object.keys(payload).sort()).toEqual(PAYLOAD_KEYS)
    expect(payload.debugMode).toBe(true)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the save panel only for unsaved changes and hides it after a successful save', async () => {
    const wrapper = await mountPage()

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    await checkboxFor(wrapper, 'Сохранять старые конфиги Minecraft').setValue(true)

    const bar = wrapper.get('.settings-save-bar')
    expect(bar.text()).toContain('Есть несохранённые изменения')
    expect(bar.get('.settings-save-bar__btn').text()).toBe('Сохранить')

    await bar.get('.settings-save-bar__btn').trigger('click')
    await flushPromises()

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows skeletons instead of rows and no save panel while the section loads', async () => {
    useCoreStore().launcherConfig = null
    vi.mocked(getAppInitData).mockImplementationOnce(
      () => new Promise<AppInitData>(() => {}),
    )

    const wrapper = mount(LauncherPage)
    await flushPromises()

    const loading = wrapper.get('.settings-page-shell__loading')
    expect(loading.attributes('aria-hidden')).toBe('true')
    expect(wrapper.findAll('.skeleton').length).toBeGreaterThan(0)
    expect(wrapper.find('.settings-section').exists()).toBe(false)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
    expect(wrapper.find('.settings-save-bar__btn').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the load error with a retry action above the cards', async () => {
    useCoreStore().launcherConfig = null
    vi.mocked(getAppInitData).mockRejectedValueOnce(
      new Error('Не удалось загрузить настройки лаунчера'),
    )
    const wrapper = await mountPage()

    const error = wrapper.get('.load-error-row')
    expect(error.text()).toContain('Не удалось загрузить настройки лаунчера')
    expect(error.attributes('role')).toBe('alert')
    const retry = error.findAll('button').find((item) => item.text() === 'Повторить')
    expect(retry).toBeDefined()
    if (!retry) return
    const firstSection = wrapper.get('.settings-section')
    expect(
      error.element.compareDocumentPosition(firstSection.element) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy()

    vi.mocked(getAppInitData).mockResolvedValueOnce(makeAppInitData(makeLauncherConfig(LAUNCHER_PAGE_CONFIG)))
    await retry.trigger('click')
    await flushPromises()

    expect(getAppInitData).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.load-error-row').exists()).toBe(false)

    wrapper.unmount()
  })

  it('keeps the save panel hidden and the edited values after a load error', async () => {
    useCoreStore().launcherConfig = null
    vi.mocked(getAppInitData).mockRejectedValueOnce(new Error('disk locked'))
    const wrapper = await mountPage()

    expect(wrapper.find('.load-error-row').exists()).toBe(true)

    await checkboxFor(wrapper, 'Показывать страницу отладки').setValue(true)

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
    expect(wrapper.find('.settings-save-bar__btn').exists()).toBe(false)
    expect(isChecked(checkboxFor(wrapper, 'Показывать страницу отладки'))).toBe(true)

    wrapper.unmount()
  })

  it('accepts an empty limit and whole numbers from 1 to 10000000', async () => {
    const wrapper = await mountPage()

    for (const value of ['', '1', '10000000']) {
      await speedInput(wrapper).setValue(value)
      expect(hasSpeedLimitError(wrapper)).toBe(false)
    }

    wrapper.unmount()
  })

  it('rejects zero, negative, fractional and oversized limits and blocks the save', async () => {
    const wrapper = await mountPage()

    for (const value of ['0', '-5', '12.5', '10000001']) {
      await speedInput(wrapper).setValue(value)
      expect(hasSpeedLimitError(wrapper)).toBe(true)
      expect(speedInput(wrapper).attributes('aria-invalid')).toBe('true')
    }

    await speedInput(wrapper).setValue('0')
    await saveButton(wrapper).trigger('click')
    await flushPromises()

    expect(saveLauncherSettings).not.toHaveBeenCalled()
    expect(useNotificationStore().message).toBe(SPEED_LIMIT_ERROR)

    wrapper.unmount()
  })

  it('removes the appearance card and keeps the animations row in the advanced card', async () => {
    const wrapper = await mountPage()

    expect(sectionTitles(wrapper)).not.toContain('Внешний вид')
    expect(wrapper.find('[role="group"][aria-label="Режим темы"]').exists()).toBe(false)
    expect(wrapper.find('[role="radiogroup"][aria-label="Тема оформления"]').exists()).toBe(false)

    const advanced = sectionByTitle(wrapper, 'Продвинутое')
    expect(advanced.text()).toContain('Анимации интерфейса')

    await checkboxFor(advanced, 'Анимации интерфейса').setValue(false)
    await flushPromises()

    expect(saveAnimationsEnabled).toHaveBeenCalledWith(false)

    wrapper.unmount()
  })

  it('reads every setting back into the form and writes the same values on save', async () => {
    vi.mocked(isAutostartEnabled).mockResolvedValue(true)
    useCoreStore().launcherConfig = makeLauncherConfig({
      ...LAUNCHER_PAGE_CONFIG,
      startWithSystem: true,
      closeAfterLaunch: true,
      minimizeToTray: true,
      systemNotifications: true,
      discordActivity: true,
      downloadSpeedLimit: 512,
      autoUpdate: false,
      keepOldConfigs: true,
      debugMode: true,
    })
    const wrapper = await mountPage()

    expect((pathInput(wrapper).element as HTMLInputElement).value).toBe('/launcher')
    expect((speedInput(wrapper).element as HTMLInputElement).value).toBe('512')
    const expectedState: Record<string, boolean> = {
      'Запускать лаунчер при старте системы': true,
      'Закрывать лаунчер после запуска игры': true,
      'Сворачивать в трей при закрытии': true,
      'Системные уведомления при свёрнутом лаунчере': true,
      'Показывать статус в Discord': true,
      'Обновлять лаунчер автоматически': false,
      'Сохранять старые конфиги Minecraft': true,
      'Показывать страницу отладки': true,
    }
    for (const [label, expected] of Object.entries(expectedState)) {
      expect(isChecked(checkboxFor(wrapper, label))).toBe(expected)
    }

    await checkboxFor(wrapper, 'Показывать страницу отладки').setValue(false)
    await saveButton(wrapper).trigger('click')
    await flushPromises()

    expect(saveLauncherSettings).toHaveBeenCalledWith({
      startWithSystem: true,
      closeAfterLaunch: true,
      minimizeToTray: true,
      systemNotifications: true,
      discordActivity: true,
      downloadSpeedLimit: 512,
      autoUpdate: false,
      keepOldConfigs: true,
      debugMode: false,
    })

    wrapper.unmount()
  })

  it('asks before changing the install folder and keeps the path when declined', async () => {
    vi.mocked(selectDirectory).mockResolvedValue('/new/location')
    const wrapper = await mountPage()

    await browseButton(wrapper).trigger('click')
    await flushPromises()
    expect((pathInput(wrapper).element as HTMLInputElement).value).toBe('/new/location/Limacina')

    await saveButton(wrapper).trigger('click')
    await flushPromises()

    const notification = useNotificationStore()
    expect(notification.popupMessage).toContain(CHANGE_PATH_CONFIRM)

    notification.resolvePopup(false)
    await flushPromises()

    expect(saveLauncherSettings).not.toHaveBeenCalled()
    expect((pathInput(wrapper).element as HTMLInputElement).value).toBe('/launcher')

    wrapper.unmount()
  })

  it('shows the save error, keeps the edited values and the dirty form', async () => {
    vi.mocked(saveLauncherSettings).mockRejectedValueOnce(new Error('disk full'))
    const wrapper = await mountPage()

    await checkboxFor(wrapper, 'Показывать страницу отладки').setValue(true)
    await saveButton(wrapper).trigger('click')
    await flushPromises()

    expect(useNotificationStore().message).toBe('disk full')
    expect(isChecked(checkboxFor(wrapper, 'Показывать страницу отладки'))).toBe(true)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)

    wrapper.unmount()
  })
})
