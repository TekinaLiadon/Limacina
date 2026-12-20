import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick, type ComponentPublicInstance } from 'vue'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { vFocus } from '@/06-shared'
import {
  useCoreStore,
  useLaunchStore,
  useNotificationStore,
  useOptionalModsStore,
  useProjectSettingsStore,
} from '@/05-entities'
import ProjectPage from '../settings/ProjectPage.vue'
import SettingsRow from '@/03-widgets/tabs/settings/SettingsRow.vue'
import SettingsSection from '@/03-widgets/tabs/settings/SettingsSection.vue'
import MemorySlider from '@/03-widgets/tabs/settings/MemorySlider.vue'
import JvmPreset from '@/03-widgets/tabs/settings/JvmPreset.vue'
import Checkbox from '@/06-shared/components/Checkbox.vue'
import ProjectJava from '@/03-widgets/tabs/settings/project/ProjectJava.vue'
import { stubMatchMedia, stubOffsetParent } from '@/test-support/dom'
import { makeLauncherConfig, makeProjectConfig as projectConfigFixture } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

const api = vi.hoisted(() => ({
  authLogins: vi.fn(),
  availableCpuCores: vi.fn(),
  clearMinecraftConfig: vi.fn(),
  clearSession: vi.fn(),
  copyToClipboard: vi.fn(),
  deleteProject: vi.fn(),
  getServerConnectUrl: vi.fn(),
  killGameProcess: vi.fn(),
  loadSettingsProject: vi.fn(),
  probeJava: vi.fn(),
  refreshManifests: vi.fn(),
  saveCurrentProject: vi.fn(),
  saveSettingsProject: vi.fn(),
  selectJavaFolder: vi.fn(),
}))

const router = vi.hoisted(() => ({
  push: vi.fn(),
  replace: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogins: api.authLogins,
  availableCpuCores: api.availableCpuCores,
  clearMinecraftConfig: api.clearMinecraftConfig,
  clearSession: api.clearSession,
  deleteProject: api.deleteProject,
  getServerConnectUrl: api.getServerConnectUrl,
  killGameProcess: api.killGameProcess,
  loadSettingsProject: api.loadSettingsProject,
  probeJava: api.probeJava,
  refreshManifests: api.refreshManifests,
  saveCurrentProject: api.saveCurrentProject,
  saveSettingsProject: api.saveSettingsProject,
  selectJavaFolder: api.selectJavaFolder,
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  copyToClipboard: api.copyToClipboard,
}))

vi.mock('vue-router', () => ({
  useRouter: (): { push: (route: unknown) => void; replace: (route: unknown) => void } => router,
}))

const PROJECT = 'Cordelia'

const makeConfig = (overrides: Parameters<typeof projectConfigFixture>[0] = {}) =>
  projectConfigFixture({
    projectName: PROJECT,
    mcVersion: '1.21.4',
    modLoader: 'fabric',
    loaderVersion: '0.16.0',
    javaPath: '/usr/lib/jvm/java-21',
    javaVersion: 21,
    jvmArgs: [],
    minMemory: '-Xms512M',
    maxMemory: '-Xmx4G',
    online: true,
    ...overrides,
  })

const must = <T>(value: T | undefined, what: string): T => {
  if (value === undefined) throw new Error(`Не найдено: ${what}`)
  return value
}

const sectionOf = <VM>(wrapper: VueWrapper<VM>, title: string): VueWrapper<InstanceType<typeof SettingsSection>> =>
  must(
    wrapper.findAllComponents(SettingsSection).find((section) => section.props('title') === title),
    `секция «${title}»`,
  )

const rowsOf = <VM>(scope: VueWrapper<VM>): VueWrapper<InstanceType<typeof SettingsRow>>[] =>
  scope.findAllComponents(SettingsRow)

const rowOf = <VM>(scope: VueWrapper<VM>, label: string): VueWrapper<InstanceType<typeof SettingsRow>> =>
  must(rowsOf(scope).find((row) => row.props('label') === label), `строка «${label}»`)

const rowContaining = <VM>(scope: VueWrapper<VM>, text: string): VueWrapper<InstanceType<typeof SettingsRow>> =>
  must(rowsOf(scope).find((row) => row.text().includes(text)), `строка с текстом «${text}»`)

const buttonByText = <VM>(scope: VueWrapper<VM>, text: string): DOMWrapper<Element> =>
  must(scope.findAll('button').find((button) => button.text().includes(text)), `кнопка «${text}»`)

const checkboxByLabel = <VM>(scope: VueWrapper<VM>, label: string): VueWrapper<InstanceType<typeof Checkbox>> =>
  must(scope.findAllComponents(Checkbox).find((box) => box.props('label') === label), `флажок «${label}»`)

let restoreOffsetParent: () => void = () => {}
let mountedWrapper: VueWrapper<ComponentPublicInstance> | null = null

beforeAll((): void => {
  restoreOffsetParent = stubOffsetParent()
  stubMatchMedia()
})

afterAll((): void => {
  restoreOffsetParent()
  vi.unstubAllGlobals()
})

beforeEach((): void => {
  setActivePinia(createPinia())
  vi.spyOn(console, 'error').mockImplementation(() => {})
  for (const mock of Object.values(api)) mock.mockReset()
  api.authLogins.mockResolvedValue([])
  api.availableCpuCores.mockResolvedValue(8)
  api.clearMinecraftConfig.mockResolvedValue('Папка переименована')
  api.copyToClipboard.mockResolvedValue(undefined)
  api.deleteProject.mockResolvedValue(
    makeLauncherConfig({ projectNames: ['Other'], currentProject: 'Other', animationsEnabled: false }),
  )
  api.getServerConnectUrl.mockResolvedValue('https://join.example.com')
  api.loadSettingsProject.mockResolvedValue(makeConfig())
  api.probeJava.mockResolvedValue({ javaPath: '/usr/lib/jvm/java-21/bin/java', javaVersion: 21 })
  api.refreshManifests.mockResolvedValue('Манифесты обновлены')
  api.saveSettingsProject.mockResolvedValue(makeConfig())
  api.selectJavaFolder.mockResolvedValue('/usr/lib/jvm/java-21')

  const core = useCoreStore()
  setProjectScope(core, PROJECT)
  core.totalMemoryMb = 8192
  core.envProjectName = ''
  useOptionalModsStore().setList(PROJECT, [
    { path: '/mods/zoom.jar', hash: 'a' },
    { path: '/mods/sodium.jar', hash: 'b' },
  ])
})

afterEach((): void => {
  mountedWrapper?.unmount()
  mountedWrapper = null
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

const mountPage = (): VueWrapper<ComponentPublicInstance> => {
  const wrapper = mount(ProjectPage, {
    attachTo: document.body,
    global: { directives: { focus: vFocus } },
  }) as unknown as VueWrapper<ComponentPublicInstance>
  mountedWrapper = wrapper
  return wrapper
}

const mountLoadedPage = async (): Promise<VueWrapper<ComponentPublicInstance>> => {
  const wrapper = mountPage()
  await vi.waitFor(() => expect(useProjectSettingsStore().isLoaded).toBe(true))
  await flushPromises()
  return wrapper
}

const sectionTitles = (wrapper: VueWrapper<ComponentPublicInstance>): string[] =>
  wrapper.findAll('.settings-section__title').map((title) => title.text())

describe('ProjectPage: шапка и карточки', () => {
  it('TC-1: показывает заголовок Проект, подзаголовок профиля и семь карточек в порядке кадра', async () => {
    const wrapper = await mountLoadedPage()

    const header = wrapper.find('.settings-page-header')
    expect(header.exists()).toBe(true)
    expect(header.find('.settings-page-header__title').text()).toBe('Проект')
    expect(header.find('.settings-page-header__subtitle').text()).toBe('Cordelia, 1.21.4, Fabric')

    expect(sectionTitles(wrapper)).toEqual([
      'Сборка',
      'Запуск',
      'Необязательные моды',
      'Java',
      'Подключение к серверу',
      'Обслуживание',
      'Опасная зона',
    ])
    expect(wrapper.findAllComponents(SettingsSection)).toHaveLength(7)
  })

  it('TC-2: карточка Сборка держит информационные строки, поле версии загрузчика, строку списков версий с подсказкой и автозаход', async () => {
    const wrapper = await mountLoadedPage()
    const build = sectionOf(wrapper, 'Сборка')

    const rows = rowsOf(build)
    expect(rows.map((row) => row.props('label'))).toEqual([
      'Версия Minecraft',
      'Загрузчик модов',
      'Версия загрузчика',
      'Списки версий',
      'Автозаход на сервер при запуске',
    ])

    expect(rowOf(build, 'Версия Minecraft').text()).toContain('1.21.4')
    expect(rowOf(build, 'Загрузчик модов').text()).toContain('Fabric')
    expect(rowOf(build, 'Версия загрузчика').find('input').exists()).toBe(true)

    const versionsRow = rowOf(build, 'Списки версий')
    expect(versionsRow.find('.settings-row__hint').text()).toBe('Версии Minecraft и загрузчиков')
    expect(buttonByText(versionsRow, 'Обновить списки версий').exists()).toBe(true)

    const autoJoin = rowOf(build, 'Автозаход на сервер при запуске')
    await autoJoin.find('input[type="checkbox"]').setValue(true)
    expect(useProjectSettingsStore().config.autoJoinServer).toBe(true)
  })

  it('TC-3: карточка Запуск держит ползунок памяти с подсказкой, ядра с предупреждением, пресет и многострочное поле JVM', async () => {
    const wrapper = await mountLoadedPage()
    const run = sectionOf(wrapper, 'Запуск')

    const memoryRow = must(rowsOf(run).find((row) => row.findComponent(MemorySlider).exists()), 'строка памяти')
    expect(memoryRow.find('.settings-row__hint').exists()).toBe(true)

    const coresRow = rowContaining(run, 'Ядра CPU')
    expect(coresRow.text()).toMatch(/Авто/)
    expect(coresRow.text()).not.toMatch(/SerialGC/)

    useProjectSettingsStore().config.cpuCores = 1
    await nextTick()

    expect(coresRow.text()).toMatch(/SerialGC/)

    expect(must(rowsOf(run).find((row) => row.findComponent(JvmPreset).exists()), 'строка пресета')).toBeDefined()
    expect(rowContaining(run, 'JVM аргументы').find('textarea').exists()).toBe(true)
  })

  it('TC-3: карточка Java держит путь с кнопкой выбора и строку другой Java с кнопкой загрузки', async () => {
    const wrapper = await mountLoadedPage()
    const java = sectionOf(wrapper, 'Java')

    const pathRow = rowOf(java, 'Путь к Java')
    expect(pathRow.find('input').exists()).toBe(true)
    await buttonByText(pathRow, 'Выбрать').trigger('click')
    await flushPromises()
    expect(api.selectJavaFolder).toHaveBeenCalledTimes(1)

    const altRow = rowContaining(java, 'Другая Java')
    expect(buttonByText(altRow, 'Загрузить другую Java').exists()).toBe(true)
  })

  it('TC-4: для серверного профиля строки подключения с получением и копированием ссылки, для локального карточки нет', async () => {
    const wrapper = await mountLoadedPage()
    const connect = sectionOf(wrapper, 'Подключение к серверу')

    const connectRows = rowsOf(connect)
    expect(connectRows).toHaveLength(2)
    const [addressRow, playersRow] = connectRows
    expect(must(addressRow, 'строка адреса').text()).toContain('Адрес для подключения')
    expect(must(playersRow, 'строка ссылки').text()).toContain('Ссылка для игроков')

    await buttonByText(connect, 'Получить url').trigger('click')
    await flushPromises()
    expect(api.getServerConnectUrl).toHaveBeenCalledWith(PROJECT)

    const players = rowContaining(connect, 'Ссылка для игроков')
    expect(players.find('input').exists()).toBe(true)
    expect(players.find('input').element.value).toBe('https://join.example.com')
    await buttonByText(players, 'Скопировать').trigger('click')
    await flushPromises()
    expect(api.copyToClipboard).toHaveBeenCalledWith('https://join.example.com')
  })

  it('TC-4: карточка Обслуживание держит строку целостности файлов с кнопкой проверки', async () => {
    const wrapper = await mountLoadedPage()
    const maintenance = sectionOf(wrapper, 'Обслуживание')

    const integrityRow = rowOf(maintenance, 'Целостность файлов')
    expect(buttonByText(integrityRow, 'Проверить').exists()).toBe(true)
  })

  it('TC-5: карточка модов показывает флажок на каждый мод и меняет optionalMods', async () => {
    const wrapper = await mountLoadedPage()
    const mods = sectionOf(wrapper, 'Необязательные моды')

    const zoom = checkboxByLabel(mods, 'zoom.jar')
    expect(checkboxByLabel(mods, 'sodium.jar')).toBeDefined()

    await zoom.find('input[type="checkbox"]').setValue(true)
    expect(useProjectSettingsStore().config.optionalMods).toEqual(['/mods/zoom.jar'])

    await zoom.find('input[type="checkbox"]').setValue(false)
    expect(useProjectSettingsStore().config.optionalMods).toEqual([])
  })

  it('TC-5: карточка модов скрыта для vanilla-загрузчика', async () => {
    api.loadSettingsProject.mockResolvedValue(makeConfig({ modLoader: 'vanilla' }))
    const wrapper = await mountLoadedPage()

    expect(sectionTitles(wrapper)).not.toContain('Необязательные моды')
  })

  it('TC-5: карточка модов скрыта для локального профиля', async () => {
    api.loadSettingsProject.mockResolvedValue(makeConfig({ online: false }))
    const wrapper = await mountLoadedPage()

    expect(sectionTitles(wrapper)).not.toContain('Необязательные моды')
  })

  it('TC-5: карточка модов скрыта при пустом списке модов', async () => {
    useOptionalModsStore().setList(PROJECT, [])
    const wrapper = await mountLoadedPage()

    expect(sectionTitles(wrapper)).not.toContain('Необязательные моды')
  })

  it('TC-6: опасная зона это отдельная карточка с заголовком ошибки, очистка всегда, удаление только при доступности', async () => {
    const wrapper = await mountLoadedPage()
    const danger = sectionOf(wrapper, 'Опасная зона')

    expect(danger.classes()).toContain('settings-section--danger')
    expect(buttonByText(danger, 'Очистить конфиги игры').exists()).toBe(true)
    expect(buttonByText(danger, 'Удалить проект').exists()).toBe(true)

    useCoreStore().envProjectName = PROJECT
    await nextTick()

    expect(danger.text()).not.toContain('Удалить проект')
    expect(buttonByText(danger, 'Очистить конфиги игры').exists()).toBe(true)
  })

  it('TC-6: кнопка очистки конфигов запускает обработчик очистки', async () => {
    const wrapper = await mountLoadedPage()
    const danger = sectionOf(wrapper, 'Опасная зона')

    await buttonByText(danger, 'Очистить конфиги игры').trigger('click')
    await nextTick()

    expect(useNotificationStore().popupVisible).toBe(true)
    useNotificationStore().resolvePopup(false)
    await flushPromises()
  })
})

describe('ProjectPage: форма и действия', () => {
  it('TC-7: правка поля делает форму грязной, сохранение отправляет поля и убирает панель после успеха', async () => {
    const wrapper = await mountLoadedPage()
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    const versionInput = rowOf(sectionOf(wrapper, 'Сборка'), 'Версия загрузчика').find('input')
    await versionInput.setValue('0.16.1')

    expect(useProjectSettingsStore().isDirty).toBe(true)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)

    api.saveSettingsProject.mockResolvedValue(makeConfig({ loaderVersion: '0.16.1' }))
    await wrapper.find('.settings-save-bar__btn').trigger('click')
    await flushPromises()

    expect(api.saveSettingsProject).toHaveBeenCalledWith(expect.objectContaining({ loaderVersion: '0.16.1' }))
    expect(useProjectSettingsStore().isDirty).toBe(false)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
  })

  it('TC-8: ошибка JVM показывается под полем и блокирует сохранение, после исправления сохраняется', async () => {
    const wrapper = await mountLoadedPage()
    const jvmRow = rowContaining(sectionOf(wrapper, 'Запуск'), 'JVM аргументы')
    const field = jvmRow.find('textarea')
    expect(field.exists()).toBe(true)

    await field.setValue('"-Xmx2G"')
    await nextTick()

    expect(jvmRow.text()).toContain('Кавычки')
    await wrapper.find('.settings-save-bar__btn').trigger('click')
    await flushPromises()
    expect(api.saveSettingsProject).not.toHaveBeenCalled()
    expect(useNotificationStore().message).not.toBe('')

    await field.setValue('-Xmx2G -XX:+UseG1GC')
    await nextTick()
    expect(jvmRow.text()).not.toContain('Кавычки')

    await wrapper.find('.settings-save-bar__btn').trigger('click')
    await flushPromises()
    expect(api.saveSettingsProject).toHaveBeenCalledTimes(1)
  })

  it('TC-9: обновление списков версий показывает загрузку, блокирует кнопку и присылает уведомление', async () => {
    const wrapper = await mountLoadedPage()
    let release: (message: string) => void = () => {}
    api.refreshManifests.mockImplementationOnce(
      () => new Promise<string>((resolve) => { release = resolve }),
    )
    const refresh = buttonByText(sectionOf(wrapper, 'Сборка'), 'Обновить списки версий')

    await refresh.trigger('click')
    await nextTick()

    expect(refresh.attributes('disabled')).toBeDefined()
    expect(refresh.attributes('aria-busy')).toBe('true')

    release('Манифесты обновлены')
    await flushPromises()

    expect(useNotificationStore().message).toBe('Манифесты обновлены')
  })

  it('TC-9: кнопка обновления недоступна во время сохранения', async () => {
    const wrapper = await mountLoadedPage()
    api.saveSettingsProject.mockImplementationOnce(() => new Promise(() => {}))
    await rowOf(sectionOf(wrapper, 'Сборка'), 'Версия загрузчика').find('input').setValue('0.16.1')
    await wrapper.find('.settings-save-bar__btn').trigger('click')
    await nextTick()

    expect(buttonByText(sectionOf(wrapper, 'Сборка'), 'Обновить списки версий').attributes('disabled')).toBeDefined()
  })

  it('TC-10: смена пути Java открывает выбор папки, а при ошибке проверки путь не меняется и приходит уведомление', async () => {
    const wrapper = await mountLoadedPage()
    api.selectJavaFolder.mockResolvedValue('/broken/java')
    api.probeJava.mockRejectedValue(new Error('Java не найдена'))
    const pathRow = rowOf(sectionOf(wrapper, 'Java'), 'Путь к Java')

    await buttonByText(pathRow, 'Выбрать').trigger('click')
    await flushPromises()

    expect(api.selectJavaFolder).toHaveBeenCalledTimes(1)
    expect(useProjectSettingsStore().config.javaPath).toBe('/usr/lib/jvm/java-21')
    expect(useNotificationStore().message).toBe('Java не найдена')
  })

  it('TC-11: кнопка получения url показывает загрузку, копирование копирует ссылку, ошибка получения идёт уведомлением', async () => {
    const wrapper = await mountLoadedPage()
    let release: (url: string) => void = () => {}
    api.getServerConnectUrl.mockImplementationOnce(
      () => new Promise<string>((resolve) => { release = resolve }),
    )
    const connect = sectionOf(wrapper, 'Подключение к серверу')
    const getButton = buttonByText(connect, 'Получить url')

    await getButton.trigger('click')
    await nextTick()
    expect(getButton.attributes('disabled')).toBeDefined()
    expect(getButton.attributes('aria-busy')).toBe('true')

    release('https://join.example.com')
    await flushPromises()

    await buttonByText(connect, 'Скопировать').trigger('click')
    await flushPromises()
    expect(api.copyToClipboard).toHaveBeenCalledWith('https://join.example.com')
    expect(useNotificationStore().message).toBe('Ссылка скопирована')

    api.getServerConnectUrl.mockRejectedValueOnce(new Error('server offline'))
    await buttonByText(connect, 'Получить url').trigger('click')
    await flushPromises()
    expect(useNotificationStore().message).toBe('server offline')
  })

  it('TC-16: ProjectJava передаёт замену Java на страницу и перезагружает конфиг', async () => {
    const wrapper = await mountLoadedPage()
    const javaWidget = must(wrapper.findAllComponents(ProjectJava)[0], 'виджет ProjectJava')

    javaWidget.vm.$emit('java-replaced')
    await flushPromises()

    expect(useCoreStore().projectConfig?.projectName).toBe(PROJECT)
    expect(api.loadSettingsProject.mock.calls.length).toBeGreaterThanOrEqual(2)
  })

  it('TC-17: очистка конфигов идёт через подтверждение, отказ ничего не делает, согласие вызывает команду', async () => {
    const wrapper = await mountLoadedPage()
    const danger = sectionOf(wrapper, 'Опасная зона')
    const notification = useNotificationStore()

    await buttonByText(danger, 'Очистить конфиги игры').trigger('click')
    await nextTick()
    expect(notification.popupVisible).toBe(true)
    expect(notification.popupMessage).toContain('сохранении старых конфигов')
    expect(notification.popupMessage).toContain('переименована')
    notification.resolvePopup(false)
    await flushPromises()
    expect(api.clearMinecraftConfig).not.toHaveBeenCalled()

    await buttonByText(danger, 'Очистить конфиги игры').trigger('click')
    await nextTick()
    notification.resolvePopup(true)
    await flushPromises()

    expect(api.clearMinecraftConfig).toHaveBeenCalledWith(PROJECT)
    expect(notification.message).toBe('Папка переименована')
  })

  it('TC-18: удаление идёт через подтверждение с текстом о безвозвратности и после успеха переключает проект', async () => {
    const wrapper = await mountLoadedPage()
    const danger = sectionOf(wrapper, 'Опасная зона')
    const notification = useNotificationStore()
    api.loadSettingsProject.mockResolvedValue(makeConfig({ projectName: 'Other' }))

    await buttonByText(danger, 'Удалить проект').trigger('click')
    await nextTick()
    expect(notification.popupVisible).toBe(true)
    expect(notification.popupMessage).toContain('безвозвратно')
    expect(notification.popupMessage).toContain('модами, конфигами и сохранениями')
    notification.resolvePopup(false)
    await flushPromises()
    expect(api.deleteProject).not.toHaveBeenCalled()

    await buttonByText(danger, 'Удалить проект').trigger('click')
    await nextTick()
    notification.resolvePopup(true)
    await flushPromises()

    expect(api.deleteProject).toHaveBeenCalledWith(PROJECT)
    expect(useCoreStore().currentProject).toBe('Other')
  })

  it('TC-18: после удаления последнего проекта страница уходит на добавление профиля', async () => {
    const wrapper = await mountLoadedPage()
    api.deleteProject.mockResolvedValue(
      makeLauncherConfig({ projectNames: [], currentProject: null, animationsEnabled: false }),
    )

    await buttonByText(sectionOf(wrapper, 'Опасная зона'), 'Удалить проект').trigger('click')
    await nextTick()
    useNotificationStore().resolvePopup(true)
    await flushPromises()

    expect(router.push).toHaveBeenCalledWith({ name: 'AddProfile' })
  })

  it('TC-18: при идущей игре удаление запрещено и подтверждение не появляется', async () => {
    const wrapper = await mountLoadedPage()
    useLaunchStore().gameUsernames = ['alice']

    await buttonByText(sectionOf(wrapper, 'Опасная зона'), 'Удалить проект').trigger('click')
    await nextTick()

    expect(useNotificationStore().message).toBe('Нельзя удалить проект, пока запущена игра')
    expect(useNotificationStore().popupVisible).toBe(false)
    expect(api.deleteProject).not.toHaveBeenCalled()
  })

  it('TC-20: ошибка загрузки показывает плашку с повтором, панель сохранения не появляется, повтор загружает форму', async () => {
    api.loadSettingsProject.mockRejectedValueOnce(new Error('config locked'))
    const wrapper = mountPage()
    await vi.waitFor(() => expect(useProjectSettingsStore().loadError).toBe('config locked'))
    await flushPromises()

    const errorRow = wrapper.find('.load-error-row')
    expect(errorRow.exists()).toBe(true)
    expect(errorRow.text()).toContain('config locked')
    expect(errorRow.attributes('role')).toBe('alert')
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    api.loadSettingsProject.mockResolvedValue(makeConfig())
    await buttonByText(wrapper, 'Повторить').trigger('click')
    await vi.waitFor(() => expect(useProjectSettingsStore().isLoaded).toBe(true))
    expect(wrapper.find('.load-error-row').exists()).toBe(false)
  })

  it('TC-20: ошибка сохранения идёт уведомлением, введённые значения остаются', async () => {
    const wrapper = await mountLoadedPage()
    const versionRow = rowOf(sectionOf(wrapper, 'Сборка'), 'Версия загрузчика')
    await versionRow.find('input').setValue('0.17.0')
    api.saveSettingsProject.mockRejectedValueOnce(new Error('disk full'))

    await wrapper.find('.settings-save-bar__btn').trigger('click')
    await flushPromises()

    expect(useNotificationStore().message).toBe('disk full')
    expect((versionRow.find('input').element as HTMLInputElement).value).toBe('0.17.0')
  })
})
