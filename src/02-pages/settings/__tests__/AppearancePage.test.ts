import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick } from 'vue'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { RouterView } from 'vue-router'
import { createPinia, setActivePinia } from 'pinia'
import router from '@/01-app/router'
import AppearancePage from '../AppearancePage.vue'
import SkinViewer from '@/03-widgets/tabs/settings/SkinViewer.vue'
import { ModelTab } from '@/03-widgets'
import SettingsSection from '@/03-widgets/tabs/settings/SettingsSection.vue'
import { useSettingsNav, useTheme } from '@/04-features'
import {
  THEME_FAMILIES,
  useAccountsStore,
  useCoreStore,
  useSettingsStore,
} from '@/05-entities'
import type { UserContentItem } from '@/06-shared'
import { stubMatchMedia } from '@/test-support/dom'
import { makeProjectConfig } from '@/test-support/fixtures'
import {
  authLogins,
  authRefresh,
  getOfflineSkin,
  getOfflineSkinModel,
  getProfileSkin,
  getSessionInfo,
  listSkins,
  saveCurrentProject,
  setActiveSkin,
  uploadSkin,
} from '@/06-shared/api'
import { setProjectScope } from '@/test-support/projectScope'

const shared = vi.hoisted(() => ({
  copyToClipboard: vi.fn(),
  selectFile: vi.fn(),
  saveTheme: vi.fn(),
  setWindowBackgroundColor: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  getOfflineSkin: vi.fn(),
  getOfflineSkinModel: vi.fn(),
  getProfileSkin: vi.fn(),
  getSessionInfo: vi.fn(),
  listSkins: vi.fn(),
  saveCurrentProject: vi.fn(),
  saveTheme: shared.saveTheme,
  setActiveSkin: vi.fn(),
  setWindowBackgroundColor: shared.setWindowBackgroundColor,
  uploadSkin: vi.fn(),
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  copyToClipboard: shared.copyToClipboard,
  saveTheme: shared.saveTheme,
  selectFile: shared.selectFile,
  setWindowBackgroundColor: shared.setWindowBackgroundColor,
}))

vi.mock('@/04-features', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/04-features')>()
  const { ref: createRef } = await import('vue')
  return {
    ...actual,
    useProjectSettings: () => ({ config: createRef({ online: true }), isLoaded: createRef(true) }),
    useSettingsDirtyGuard: (): void => {},
  }
})

vi.mock('@/03-widgets', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/03-widgets')>()
  const vue = await import('vue')
  return {
    ...actual,
    ModelTab: vue.defineComponent({
      name: 'ModelTab',
      template:
        '<section class="settings-section"><h3 class="settings-section__title">Модель</h3>' +
        '<div class="settings-row"><span class="settings-row__label">Формат модели</span></div>' +
        '<div class="model-tab__panels">' +
        '<button type="button" aria-pressed="true">CPM</button>' +
        '<button type="button" aria-pressed="false">BlockBench</button>' +
        '<button type="button" aria-pressed="false">Figura</button>' +
        'Загрузите модель</div></section>',
    }),
  }
})

vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: (): { onDragDropEvent: () => Promise<() => void> } => ({
    onDragDropEvent: async (): Promise<() => void> => () => {},
  }),
}))

const createObjectURLMock = vi.fn((): string => 'blob:mock-url')
const revokeObjectURLMock = vi.fn()
URL.createObjectURL = createObjectURLMock
URL.revokeObjectURL = revokeObjectURLMock

const createImageBitmapMock = vi.fn(async (): Promise<{ width: number; height: number; close: () => void }> => ({
  width: 64,
  height: 64,
  close: () => {},
}))
vi.stubGlobal('createImageBitmap', createImageBitmapMock)
stubMatchMedia()

const skinViewerStub = {
  name: 'SkinViewer',
  props: { skinUrl: { type: String, required: true }, slim: { type: Boolean, default: false } },
  template: '<div class="skin-viewer__canvas" />',
}

interface SelectFileOptions {
  accept: string
  maxBytes: number
  onError: (message: string) => void
  onLoad: (file: { name: string }, result: string | ArrayBuffer) => Promise<void> | void
}

interface PageMountOptions {
  path?: string
  withTheme?: boolean
}

const VALID_PNG_BYTES = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00])

const makeSkin = (id: number, name: string, active: boolean): UserContentItem => ({
  id,
  url: `https://cdn.example.com/${name}`,
  model: 'classic',
  active,
})

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

interface ButtonScope {
  findAll(selector: string): DOMWrapper<Element>[]
}

const buttonByText = (scope: ButtonScope, text: string): DOMWrapper<Element> => {
  const exact = scope.findAll('button').find((button) => normalizedText(button.text()) === text)
  if (exact) return exact
  const partial = scope.findAll('button').find((button) => normalizedText(button.text()).includes(text))
  if (!partial) throw new Error(`Кнопка «${text}» не найдена`)
  return partial
}

const sectionByTitle = (wrapper: VueWrapper, title: string): DOMWrapper<Element> => {
  const section = wrapper.findAll('.settings-section').find((candidate) => {
    const heading = candidate.find('.settings-section__title')
    return heading.exists() && normalizedText(heading.text()) === title
  })
  if (!section) throw new Error(`Карточка «${title}» не найдена`)
  return section
}

const sectionTitles = (wrapper: VueWrapper): string[] =>
  wrapper.findAll('.settings-section__title').map((node) => normalizedText(node.text()))

const themeCard = (wrapper: VueWrapper): DOMWrapper<Element> =>
  sectionByTitle(wrapper, 'Тема оформления')

const tabButton = (wrapper: VueWrapper, label: string): DOMWrapper<Element> =>
  buttonByText(wrapper, label)

const skinViewerOf = (wrapper: VueWrapper): VueWrapper<InstanceType<typeof SkinViewer>> | null => {
  const viewer = wrapper.findComponent(SkinViewer)
  return viewer.exists() ? viewer : null
}

const viewerSkinUrl = (wrapper: VueWrapper): string => {
  const viewer = skinViewerOf(wrapper)
  if (!viewer) return ''
  return String(viewer.props('skinUrl') ?? '')
}

const waitForTitle = async (wrapper: VueWrapper): Promise<void> => {
  await vi.waitFor(() => {
    const heading = wrapper.find('h2')
    expect(heading.exists()).toBe(true)
    expect(normalizedText(heading.text())).toBe('Внешний вид')
  })
}

const openSkinDialog = async (wrapper: VueWrapper): Promise<SelectFileOptions> => {
  await buttonByText(wrapper, 'Загрузить скин').trigger('click')
  const [call] = shared.selectFile.mock.calls.slice(-1)
  if (!call) throw new Error('Диалог выбора файла не открыт')
  return call[0] as SelectFileOptions
}

interface RouteModule {
  default?: unknown
}

const resolveRouteComponent = async (component: unknown): Promise<unknown> => {
  if (typeof component !== 'function') return component
  const resolved = await (component as () => Promise<RouteModule>)()
  return resolved.default ?? resolved
}

const expectLeafComponentIsAppearance = async (): Promise<void> => {
  const { matched } = router.currentRoute.value
  const [leaf] = matched.slice(-1)
  const component = leaf?.components?.default
  const resolved = await resolveRouteComponent(component)
  expect(resolved).toBe(AppearancePage)
}

const resetMocks = (): void => {
  vi.mocked(authLogins).mockReset()
  vi.mocked(authLogins).mockResolvedValue([])
  vi.mocked(authRefresh).mockReset()
  vi.mocked(authRefresh).mockResolvedValue(undefined)
  vi.mocked(getSessionInfo).mockReset()
  vi.mocked(getSessionInfo).mockResolvedValue(null)
  vi.mocked(listSkins).mockReset()
  vi.mocked(listSkins).mockResolvedValue([])
  vi.mocked(getProfileSkin).mockReset()
  vi.mocked(getProfileSkin).mockResolvedValue(new Uint8Array([1, 2, 3]))
  vi.mocked(setActiveSkin).mockReset()
  vi.mocked(setActiveSkin).mockResolvedValue(undefined)
  vi.mocked(uploadSkin).mockReset()
  vi.mocked(uploadSkin).mockResolvedValue(makeSkin(2, 'new-upload.png', true))
  vi.mocked(getOfflineSkin).mockReset()
  vi.mocked(getOfflineSkin).mockResolvedValue(new Uint8Array())
  vi.mocked(getOfflineSkinModel).mockReset()
  vi.mocked(getOfflineSkinModel).mockResolvedValue(null)
  vi.mocked(saveCurrentProject).mockReset()
  shared.copyToClipboard.mockReset()
  shared.copyToClipboard.mockResolvedValue(undefined)
  shared.selectFile.mockReset()
  shared.saveTheme.mockReset()
  shared.saveTheme.mockResolvedValue({})
  shared.setWindowBackgroundColor.mockReset()
  shared.setWindowBackgroundColor.mockResolvedValue(undefined)
  createObjectURLMock.mockReset()
  createObjectURLMock.mockReturnValue('blob:mock-url')
  revokeObjectURLMock.mockReset()
  createImageBitmapMock.mockReset()
  createImageBitmapMock.mockResolvedValue({ width: 64, height: 64, close: () => {} })
}

let mounted: VueWrapper | null = null

const mountPage = async (options: PageMountOptions = {}): Promise<VueWrapper> => {
  const target = options.path ?? '/settings/skin'
  await router.push(target)
  await router.isReady()
  const Host = defineComponent({
    name: 'AppearanceHost',
    setup() {
      if (options.withTheme === true) useTheme()
      return () => h(RouterView)
    },
  })
  mounted = mount(Host, {
    attachTo: document.body,
    global: {
      plugins: [router],
      stubs: { SkinViewer: skinViewerStub },
    },
  })
  await flushPromises()
  await nextTick()
  await flushPromises()
  return mounted
}

beforeEach((): void => {
  localStorage.clear()
  setActivePinia(createPinia())
  vi.spyOn(console, 'error').mockImplementation(() => {})
  resetMocks()
  const core = useCoreStore()
  setProjectScope(core, 'Alpha', ['Alpha', 'Beta'])
  core.setProjectConfig(makeProjectConfig({ projectName: 'Alpha', online: true, initialized: true }))
  useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
  const settingsStore = useSettingsStore()
  settingsStore.setAnimationsEnabled(true)
  settingsStore.setTheme('default', 'dark')
})

afterEach((): void => {
  vi.useRealTimers()
  mounted?.unmount()
  mounted = null
  document.body.innerHTML = ''
  document.documentElement.removeAttribute('data-theme')
  vi.restoreAllMocks()
})

describe('AppearancePage', () => {
  it('TC-1: opens with the Внешний вид heading, the theme card and the mode segment without family tiles', async () => {
    const wrapper = await mountPage()
    await waitForTitle(wrapper)

    expect(wrapper.get('h2').element.tagName).toBe('H2')
    expect(normalizedText(wrapper.get('.settings-page-header__subtitle').text())).toBe('Тема оформления')
    const card = themeCard(wrapper)
    expect(normalizedText(card.text())).toContain('Режим')
    const dark = buttonByText(card, 'Тёмная')
    const light = buttonByText(card, 'Светлая')
    expect(dark.attributes('aria-pressed')).toBe('true')
    expect(light.attributes('aria-pressed')).toBe('false')

    expect(wrapper.find('.theme-selector').exists()).toBe(false)
    for (const family of THEME_FAMILIES) {
      expect(wrapper.text()).not.toContain(family.title)
      expect(wrapper.text()).not.toContain(family.description)
    }
  })

  it('TC-2: switches between Скин and Модель tabs, keeps the selected skin and theme, and renders the model tab', async () => {
    vi.mocked(listSkins).mockResolvedValue([makeSkin(1, 'Tekina-summer.png', true)])
    createObjectURLMock
      .mockReturnValueOnce('blob:initial')
      .mockReturnValueOnce('blob:new')
      .mockReturnValue('blob:extra')
    const wrapper = await mountPage()
    await waitForTitle(wrapper)
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:initial'))

    const skinTab = tabButton(wrapper, 'Скин')
    const modelTab = tabButton(wrapper, 'Модель')
    expect(skinTab.attributes('aria-pressed')).toBe('true')
    expect(modelTab.attributes('aria-pressed')).toBe('false')

    await buttonByText(themeCard(wrapper), 'Светлая').trigger('click')
    await nextTick()
    expect(useSettingsStore().theme).toBe('default-light')

    const dialog = await openSkinDialog(wrapper)
    await dialog.onLoad({ name: 'selected.png' }, VALID_PNG_BYTES)
    await flushPromises()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:new'))

    await tabButton(wrapper, 'Модель').trigger('click')
    await vi.waitFor(() => expect(wrapper.text()).toContain('Формат модели'))
    expect(tabButton(wrapper, 'Модель').attributes('aria-pressed')).toBe('true')
    expect(tabButton(wrapper, 'Скин').attributes('aria-pressed')).toBe('false')
    const modelCard = sectionByTitle(wrapper, 'Модель')
    expect(normalizedText(modelCard.text())).toContain('Формат модели')
    expect(wrapper.findComponent(ModelTab).exists()).toBe(true)
    const formatButtons = ['CPM', 'BlockBench', 'Figura'].map((label) => buttonByText(modelCard, label))
    expect(formatButtons.filter((button) => button.attributes('aria-pressed') === 'true')).toHaveLength(1)
    expect(wrapper.find('.model-tab__panels').exists()).toBe(true)
    expect(normalizedText(wrapper.find('.model-tab__panels').text())).toContain('Загрузите модель')

    await tabButton(wrapper, 'Скин').trigger('click')
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:new'))
    expect(useSettingsStore().theme).toBe('default-light')
    expect(buttonByText(themeCard(wrapper), 'Светлая').attributes('aria-pressed')).toBe('true')
  })

  it('TC-10: switches the theme mode with save_theme and the switch animation while keeping the saved family', async () => {
    shared.saveTheme.mockResolvedValue({})
    shared.setWindowBackgroundColor.mockResolvedValue(undefined)
    useSettingsStore().setTheme('spark', 'dark')
    const wrapper = await mountPage({ withTheme: true })
    await waitForTitle(wrapper)

    vi.useFakeTimers()
    await buttonByText(themeCard(wrapper), 'Светлая').trigger('click')
    await nextTick()

    expect(shared.saveTheme).toHaveBeenCalledWith('spark-light')
    expect(useSettingsStore().theme).toBe('spark-light')
    expect(useSettingsStore().themeFamily).toBe('spark')
    expect(document.documentElement.getAttribute('data-theme')).toBe('default-dark')
    expect(buttonByText(themeCard(wrapper), 'Светлая').attributes('disabled')).toBeDefined()

    await vi.advanceTimersByTimeAsync(1500)
    await nextTick()

    expect(document.documentElement.getAttribute('data-theme')).toBe('default-light')
    expect(buttonByText(themeCard(wrapper), 'Светлая').attributes('disabled')).toBeUndefined()
  })

  it('TC-11: shows the theme card without an account and replaces the skin card with the login notice', async () => {
    useAccountsStore().clearSessionState()
    const wrapper = await mountPage()
    await waitForTitle(wrapper)

    const card = themeCard(wrapper)
    const light = buttonByText(card, 'Светлая')
    await light.trigger('click')
    await nextTick()
    expect(light.attributes('aria-pressed')).toBe('true')
    expect(useSettingsStore().theme).toBe('default-light')
    expect(wrapper.text()).toContain('Скин и модель доступны после входа в аккаунт')
    expect(wrapper.text()).not.toContain('Загрузить скин')
    expect(vi.mocked(listSkins)).not.toHaveBeenCalled()

    const account = useSettingsNav().items.value.find((item) => item.key === 'account')
    expect(account?.isAvailable).toBe(false)
    expect(account?.reason).toBe('Требуется авторизация')
  })

  it('TC-16: restores the saved session on the appearance page and shows the skin without visiting the accounts tab', async () => {
    useAccountsStore().clearSessionState()
    vi.mocked(getSessionInfo)
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ uuid: 'u-1', username: 'alice' })
    vi.mocked(authLogins).mockResolvedValue(['alice'])
    vi.mocked(listSkins).mockResolvedValue([makeSkin(1, 'Tekina-summer.png', true)])
    const wrapper = await mountPage()
    await waitForTitle(wrapper)

    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))
    expect(vi.mocked(authRefresh)).toHaveBeenCalledWith('Alpha', 'alice')
    expect(wrapper.text()).not.toContain('Скин и модель доступны после входа в аккаунт')
    expect(buttonByText(wrapper, 'Загрузить скин').exists()).toBe(true)
  })

  it('TC-17: hides the skin and reports the restore error when the token is rejected, then retries', async () => {
    useAccountsStore().clearSessionState()
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    vi.mocked(authLogins).mockResolvedValue(['alice'])
    vi.mocked(authRefresh).mockRejectedValueOnce({ code: 'auth_server', message: 'Токен истёк' })
    vi.mocked(listSkins).mockResolvedValue([makeSkin(1, 'Tekina-summer.png', true)])
    const wrapper = await mountPage()
    await waitForTitle(wrapper)

    await vi.waitFor(() => expect(wrapper.find('[role="alert"]').exists()).toBe(true))
    expect(wrapper.find('[role="alert"]').text()).toContain('Токен истёк')
    expect(wrapper.text()).not.toContain('Загрузить скин')
    expect(vi.mocked(listSkins)).not.toHaveBeenCalled()

    vi.mocked(getSessionInfo).mockResolvedValue({ uuid: 'u-1', username: 'alice' })
    await buttonByText(wrapper.find('[role="alert"]'), 'Повторить').trigger('click')

    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  })

  it('TC-12: shows the page load error with a retry', async () => {
    vi.mocked(listSkins)
      .mockRejectedValueOnce(new Error('нет сети'))
      .mockResolvedValueOnce([])
    const wrapper = await mountPage()
    await waitForTitle(wrapper)
    await vi.waitFor(() => expect(wrapper.find('[role="alert"]').exists()).toBe(true))

    const error = wrapper.find('[role="alert"]')
    expect(error.text()).toContain('Не удалось загрузить список скинов')
    await buttonByText(error, 'Повторить').trigger('click')
    await flushPromises()
    await vi.waitFor(() => expect(wrapper.text()).toContain('Загруженных скинов пока нет'))
    expect(vi.mocked(listSkins)).toHaveBeenCalledTimes(2)
  })

  it('TC-12: hides page loading placeholders from the screen reader', async () => {
    vi.mocked(listSkins).mockReturnValue(new Promise<UserContentItem[]>(() => {}))
    const wrapper = await mountPage()
    await waitForTitle(wrapper)
    const skeletons = wrapper.findAll('.skeleton')
    expect(skeletons.length).toBeGreaterThan(0)
    for (const skeleton of skeletons) {
      const hidden = skeleton.attributes('aria-hidden') === 'true'
        || skeleton.element.closest('[aria-hidden="true"]') !== null
      expect(hidden).toBe(true)
    }
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
  })

  it('TC-13: opens the appearance section on the skin tab from /settings/skin and keeps the current project', async () => {
    const wrapper = await mountPage({ path: '/settings/skin' })
    await waitForTitle(wrapper)
    await expectLeafComponentIsAppearance()

    expect(tabButton(wrapper, 'Скин').attributes('aria-pressed')).toBe('true')
    expect(tabButton(wrapper, 'Модель').attributes('aria-pressed')).toBe('false')
    expect(sectionByTitle(wrapper, 'Тема оформления').exists()).toBe(true)
    expect(useCoreStore().currentProject).toBe('Alpha')
    expect(vi.mocked(saveCurrentProject)).not.toHaveBeenCalled()

    wrapper.unmount()
    mounted = null
    const modelWrapper = await mountPage({ path: '/settings/model' })
    await waitForTitle(modelWrapper)
    await vi.waitFor(() => expect(modelWrapper.text()).toContain('Формат модели'))
    await expectLeafComponentIsAppearance()

    expect(tabButton(modelWrapper, 'Модель').attributes('aria-pressed')).toBe('true')
    expect(tabButton(modelWrapper, 'Скин').attributes('aria-pressed')).toBe('false')
    expect(useCoreStore().currentProject).toBe('Alpha')
    expect(vi.mocked(saveCurrentProject)).not.toHaveBeenCalled()
  })

  it('TC-15: renders common cards without a page save panel even after editing the theme mode', async () => {
    vi.mocked(listSkins).mockResolvedValue([makeSkin(1, 'Tekina-summer.png', true)])
    const wrapper = await mountPage()
    await waitForTitle(wrapper)
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))

    expect(sectionTitles(wrapper)).toContain('Тема оформления')
    expect(sectionTitles(wrapper)).toContain('Скин')
    const cardComponents = wrapper.findAllComponents(SettingsSection).map((section) => normalizedText(String(section.props('title') ?? '')))
    expect(cardComponents).toContain('Тема оформления')
    expect(cardComponents).toContain('Скин')
    expect(buttonByText(wrapper, 'Загрузить скин').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Сохранить').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Сбросить скин').exists()).toBe(true)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    await buttonByText(themeCard(wrapper), 'Светлая').trigger('click')
    await nextTick()
    expect(useSettingsStore().theme).toBe('default-light')
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
  })
})
