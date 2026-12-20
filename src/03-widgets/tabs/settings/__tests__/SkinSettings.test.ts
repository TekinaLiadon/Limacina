import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import SkinSettings from '../SkinSettings.vue'
import SkinViewer from '../SkinViewer.vue'
import {
  useAccountsStore,
  useCoreStore,
  useNotificationStore,
} from '@/05-entities'
import type { UserContentItem } from '@/06-shared'
import { stubMatchMedia } from '@/test-support/dom'
import { makeProjectConfig } from '@/test-support/fixtures'
import {
  deleteOfflineSkin,
  deleteSkin,
  getOfflineSkin,
  getOfflineSkinModel,
  getProfileSkin,
  listSkins,
  readSkinFile,
  saveOfflineSkin,
  setActiveSkin,
  uploadSkin,
} from '@/06-shared/api'
import { setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  deleteOfflineSkin: vi.fn(),
  deleteSkin: vi.fn(),
  getOfflineSkin: vi.fn(),
  getOfflineSkinModel: vi.fn(),
  getProfileSkin: vi.fn(),
  listSkins: vi.fn(),
  readSkinFile: vi.fn(),
  saveOfflineSkin: vi.fn(),
  setActiveSkin: vi.fn(),
  uploadSkin: vi.fn(),
}))

const shared = vi.hoisted(() => ({
  copyToClipboard: vi.fn(),
  selectFile: vi.fn(),
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  copyToClipboard: shared.copyToClipboard,
  selectFile: shared.selectFile,
}))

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
  readAs?: string
  onError: (message: string) => void
  onLoad: (file: { name: string }, result: string | ArrayBuffer) => Promise<void> | void
}

const VALID_PNG_BYTES = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00])
const FAKE_PNG_BYTES = new Uint8Array([0x52, 0x49, 0x46, 0x46, 0x24, 0x00, 0x57, 0x45, 0x42, 0x50])

const makeSkin = (id: number, name: string, active: boolean): UserContentItem => ({
  id,
  url: `https://cdn.example.com/${name}`,
  model: 'classic',
  active,
  createdAt: '2026-12-12T12:00:00',
})

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

const accessibleName = (element: Element): string => {
  const text = normalizedText(element.textContent ?? '')
  const aria = element.getAttribute('aria-label') ?? ''
  const title = element.getAttribute('title') ?? ''
  return `${text} ${aria} ${title}`.trim()
}

interface ButtonScope {
  findAll(selector: string): DOMWrapper<Element>[]
}

const buttonsByPattern = (scope: ButtonScope, pattern: RegExp): DOMWrapper<Element>[] =>
  scope.findAll('button').filter((button) => pattern.test(accessibleName(button.element)))

const buttonByText = (scope: ButtonScope, text: string): DOMWrapper<Element> => {
  const exact = scope.findAll('button').find((button) => normalizedText(button.text()) === text)
  if (exact) return exact
  const partial = scope.findAll('button').find((button) => normalizedText(button.text()).includes(text))
  if (!partial) throw new Error(`Кнопка «${text}» не найдена`)
  return partial
}

const openSkinDialog = async (wrapper: VueWrapper): Promise<SelectFileOptions> => {
  await buttonByText(wrapper, 'Загрузить скин').trigger('click')
  const [call] = shared.selectFile.mock.calls.slice(-1)
  if (!call) throw new Error('Диалог выбора файла не открыт')
  return call[0] as SelectFileOptions
}

const rowFor = (
  wrapper: VueWrapper,
  name: string,
  otherNames: string[],
): DOMWrapper<Element> => {
  const matches = wrapper.findAll('div, li, article, section, tr').filter((element) => {
    const text = element.text()
    return text.includes(name) && otherNames.every((other) => !text.includes(other))
  })
  matches.sort((left, right) => (left.element.textContent ?? '').length - (right.element.textContent ?? '').length)
  const [row] = matches
  if (!row) throw new Error(`Строка «${name}» не найдена`)
  return row
}

const skinViewerOf = (wrapper: VueWrapper): VueWrapper<InstanceType<typeof SkinViewer>> | null => {
  const viewer = wrapper.findComponent(SkinViewer)
  return viewer.exists() ? viewer : null
}

const viewerSkinUrl = (wrapper: VueWrapper): string => {
  const viewer = skinViewerOf(wrapper)
  if (!viewer) return ''
  return String(viewer.props('skinUrl') ?? '')
}

const viewerSlim = (wrapper: VueWrapper): boolean => {
  const viewer = skinViewerOf(wrapper)
  return viewer?.props('slim') === true
}

const clickButton = async (scope: ButtonScope, text: string): Promise<void> => {
  await buttonByText(scope, text).trigger('click')
}

const setupProject = (online: boolean): void => {
  const core = useCoreStore()
  setProjectScope(core, 'proj')
  core.setProjectConfig(makeProjectConfig({ online }))
  if (online) useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
}

const configureOnlineDefaults = (): void => {
  vi.mocked(listSkins).mockResolvedValue([makeSkin(1, 'Tekina-summer.png', true)])
  vi.mocked(getProfileSkin).mockResolvedValue(new Uint8Array([1, 2, 3]))
  vi.mocked(setActiveSkin).mockResolvedValue(undefined)
  vi.mocked(deleteSkin).mockResolvedValue(undefined)
  vi.mocked(uploadSkin).mockResolvedValue(makeSkin(2, 'new-upload.png', true))
  vi.mocked(readSkinFile).mockResolvedValue(new Uint8Array([1, 2, 3]))
  vi.mocked(saveOfflineSkin).mockResolvedValue(undefined)
  vi.mocked(deleteOfflineSkin).mockResolvedValue(undefined)
  vi.mocked(getOfflineSkin).mockResolvedValue(new Uint8Array())
  vi.mocked(getOfflineSkinModel).mockResolvedValue(null)
  shared.copyToClipboard.mockResolvedValue(undefined)
}

const resetMocks = (): void => {
  vi.mocked(listSkins).mockReset()
  vi.mocked(getProfileSkin).mockReset()
  vi.mocked(setActiveSkin).mockReset()
  vi.mocked(deleteSkin).mockReset()
  vi.mocked(uploadSkin).mockReset()
  vi.mocked(readSkinFile).mockReset()
  vi.mocked(saveOfflineSkin).mockReset()
  vi.mocked(deleteOfflineSkin).mockReset()
  vi.mocked(getOfflineSkin).mockReset()
  vi.mocked(getOfflineSkinModel).mockReset()
  shared.copyToClipboard.mockReset()
  shared.selectFile.mockReset()
  createObjectURLMock.mockReset()
  createObjectURLMock.mockReturnValue('blob:mock-url')
  revokeObjectURLMock.mockReset()
  createImageBitmapMock.mockReset()
  createImageBitmapMock.mockResolvedValue({ width: 64, height: 64, close: () => {} })
}

let mounted: VueWrapper | null = null

const mountSettings = (): VueWrapper => {
  mounted = mount(SkinSettings, {
    attachTo: document.body,
    global: { stubs: { SkinViewer: skinViewerStub } },
  })
  return mounted
}

beforeEach((): void => {
  localStorage.clear()
  setActivePinia(createPinia())
  vi.spyOn(console, 'error').mockImplementation(() => {})
  resetMocks()
  configureOnlineDefaults()
  setupProject(true)
})

afterEach((): void => {
  mounted?.unmount()
  mounted = null
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

describe('SkinSettings', () => {
  it('TC-3: renders the Скин card with the viewer, loaded skins title, actions and arm model segment', async () => {
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))

    const titles = wrapper.findAll('.settings-section__title').map((node) => normalizedText(node.text()))
    expect(titles).toContain('Скин')
    expect(wrapper.text()).toContain('Загруженные скины')
    expect(buttonByText(wrapper, 'Загрузить скин').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Сохранить').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Сбросить скин').exists()).toBe(true)
    expect(wrapper.find('.viewer-3d').exists()).toBe(true)
    expect(skinViewerOf(wrapper)).not.toBeNull()
    expect(wrapper.find('.skin-settings__model-mode').exists()).toBe(true)
    const modelGroup = wrapper.find('.skin-settings__model-mode')
    expect(buttonByText(modelGroup, 'Классик').exists()).toBe(true)
    expect(buttonByText(modelGroup, 'Слим').exists()).toBe(true)
    expect(wrapper.text()).toContain('Модель рук')
    expect(buttonByText(wrapper, 'Загрузить скин').find('svg').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Сохранить').find('svg').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Сбросить скин').find('svg').exists()).toBe(true)
  })

  it('TC-4: shows the active badge, activate button and copy/delete icons for an inactive skin', async () => {
    let activeId = 1
    vi.mocked(listSkins).mockImplementation(async () => [
      makeSkin(1, 'Tekina-summer.png', activeId === 1),
      makeSkin(2, 'steve-classic.png', activeId === 2),
    ])
    vi.mocked(setActiveSkin).mockImplementation(async (id: number): Promise<void> => {
      activeId = id
    })
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(wrapper.text()).toContain('Tekina-summer.png'))
    expect(wrapper.text()).toContain('steve-classic.png')

    const activeRow = rowFor(wrapper, 'Tekina-summer.png', ['steve-classic.png'])
    const inactiveRow = rowFor(wrapper, 'steve-classic.png', ['Tekina-summer.png'])
    expect(activeRow.text()).toContain('Активен')
    expect(activeRow.text()).toContain('12 декабря 2026')
    expect(inactiveRow.text()).toContain('Активировать')

    const activeDelete = buttonsByPattern(activeRow, /удал|delete|trash/i)
    expect(activeDelete.filter((button) => button.attributes('disabled') === undefined)).toHaveLength(0)
    expect(buttonsByPattern(inactiveRow, /копир|copy/i)).toHaveLength(1)
    const inactiveDelete = buttonsByPattern(inactiveRow, /удал|delete|trash/i)
    expect(inactiveDelete).toHaveLength(1)
    expect(inactiveDelete[0]?.attributes('disabled')).toBeUndefined()

    await buttonByText(inactiveRow, 'Активировать').trigger('click')
    await vi.waitFor(() => expect(setActiveSkin).toHaveBeenCalledWith(2))
  })

  it('TC-5: rejects a non-png file and an oversized file with the previous texts and keeps the current skin', async () => {
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))

    const dialog = await openSkinDialog(wrapper)
    expect(dialog.accept).toContain('.png')
    expect(dialog.accept).toContain('image/png')
    expect(dialog.maxBytes).toBe(512 * 1024)
    expect(dialog.readAs).toBe('arrayBuffer')

    dialog.onError('Допустимый формат: .png,image/png')
    await nextTick()
    expect(wrapper.text()).toContain('Допустимый формат: .png,image/png')
    expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url')

    const renamed = await openSkinDialog(wrapper)
    await renamed.onLoad({ name: 'avatar.png' }, FAKE_PNG_BYTES)
    await nextTick()
    expect(wrapper.text()).toContain('Выбранный файл не является PNG-изображением')
    expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url')

    const oversized = await openSkinDialog(wrapper)
    oversized.onError('Размер файла не должен превышать 512 КБ (загружено 600 КБ)')
    await nextTick()
    expect(wrapper.text()).toContain('Размер файла не должен превышать 512 КБ (загружено 600 КБ)')
    expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url')
    expect(vi.mocked(uploadSkin)).not.toHaveBeenCalled()
  })

  it('TC-5: uploads a valid png and shows the new skin in the viewer and in the list', async () => {
    vi.mocked(listSkins)
      .mockResolvedValueOnce([makeSkin(1, 'Tekina-summer.png', true)])
      .mockResolvedValue([
        makeSkin(2, 'new-upload.png', true),
        makeSkin(1, 'Tekina-summer.png', false),
      ])
    createObjectURLMock
      .mockReturnValueOnce('blob:initial')
      .mockReturnValueOnce('blob:new')
      .mockReturnValue('blob:extra')
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:initial'))

    const dialog = await openSkinDialog(wrapper)
    await dialog.onLoad({ name: 'new.png' }, VALID_PNG_BYTES)
    await flushPromises()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:new'))

    await clickButton(wrapper, 'Сохранить')
    await flushPromises()
    expect(vi.mocked(uploadSkin)).toHaveBeenCalledWith(VALID_PNG_BYTES, 'classic')
    await vi.waitFor(() => expect(wrapper.text()).toContain('new-upload.png'))
    expect(viewerSkinUrl(wrapper)).toBe('blob:new')
  })

  it('TC-6: confirms the reset, keeps the skin on decline and clears it on accept', async () => {
    vi.mocked(listSkins).mockResolvedValue([
      makeSkin(1, 'Tekina-summer.png', true),
      makeSkin(2, 'steve-classic.png', false),
    ])
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))
    const notification = useNotificationStore()

    await clickButton(wrapper, 'Сбросить скин')
    await vi.waitFor(() => expect(notification.popupVisible).toBe(true))
    expect(notification.popupMessage).toBe('Сбросить текущий скин?')
    notification.resolvePopup(false)
    await flushPromises()
    expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url')

    await clickButton(wrapper, 'Сбросить скин')
    await vi.waitFor(() => expect(notification.popupVisible).toBe(true))
    notification.resolvePopup(true)
    await flushPromises()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe(''))
  })

  it('TC-6: copies the skin url and shows the copy notification', async () => {
    vi.mocked(listSkins).mockResolvedValue([
      makeSkin(1, 'Tekina-summer.png', true),
      makeSkin(2, 'steve-classic.png', false),
    ])
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:mock-url'))
    const notification = useNotificationStore()

    const inactiveRow = rowFor(wrapper, 'steve-classic.png', ['Tekina-summer.png'])
    const [copyButton] = buttonsByPattern(inactiveRow, /копир|copy/i)
    if (!copyButton) throw new Error('Кнопка копирования не найдена')
    await copyButton.trigger('click')
    await vi.waitFor(() => expect(shared.copyToClipboard).toHaveBeenCalledWith('https://cdn.example.com/steve-classic.png'))
    await vi.waitFor(() => expect(notification.message).toBe('Ссылка скопирована'))
    expect(notification.visible).toBe(true)
  })

  it('TC-7: switches the arm model segment, passes slim to the viewer and uploads the chosen model', async () => {
    createObjectURLMock
      .mockReturnValueOnce('blob:initial')
      .mockReturnValueOnce('blob:new')
      .mockReturnValue('blob:extra')
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:initial'))

    const modelGroup = wrapper.find('.skin-settings__model-mode')
    expect(buttonByText(modelGroup, 'Классик').attributes('aria-pressed')).toBe('true')
    expect(buttonByText(modelGroup, 'Слим').attributes('aria-pressed')).toBe('false')
    await buttonByText(modelGroup, 'Слим').trigger('click')
    await nextTick()
    expect(buttonByText(modelGroup, 'Слим').attributes('aria-pressed')).toBe('true')
    expect(buttonByText(modelGroup, 'Классик').attributes('aria-pressed')).toBe('false')
    expect(viewerSlim(wrapper)).toBe(true)

    const dialog = await openSkinDialog(wrapper)
    await dialog.onLoad({ name: 'new.png' }, VALID_PNG_BYTES)
    await flushPromises()
    await clickButton(wrapper, 'Сохранить')
    await vi.waitFor(() => expect(vi.mocked(uploadSkin)).toHaveBeenCalledWith(VALID_PNG_BYTES, 'slim'))
  })

  it('TC-7: persists the arm model in an offline profile and restores it after reload', async () => {
    setupProject(false)
    vi.mocked(getOfflineSkin).mockResolvedValue(new Uint8Array([9, 9]))
    vi.mocked(getOfflineSkinModel).mockResolvedValueOnce('classic').mockResolvedValue('slim')
    createObjectURLMock.mockReturnValue('blob:offline')
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(wrapper)).toBe('blob:offline'))

    const modelGroup = wrapper.find('.skin-settings__model-mode')
    expect(buttonByText(modelGroup, 'Классик').attributes('aria-pressed')).toBe('true')
    await buttonByText(modelGroup, 'Слим').trigger('click')
    await vi.waitFor(() => expect(vi.mocked(saveOfflineSkin)).toHaveBeenCalledWith('proj', expect.any(Uint8Array), 'slim'))
    expect(viewerSlim(wrapper)).toBe(true)

    wrapper.unmount()
    mounted = null
    const reloaded = mountSettings()
    await vi.waitFor(() => expect(viewerSkinUrl(reloaded)).toBe('blob:offline'))
    const reloadedGroup = reloaded.find('.skin-settings__model-mode')
    expect(buttonByText(reloadedGroup, 'Слим').attributes('aria-pressed')).toBe('true')
    expect(vi.mocked(saveOfflineSkin)).toHaveBeenCalledTimes(1)
  })

  it('TC-8: shows the skin loading placeholder and row skeletons without a save panel', async () => {
    vi.mocked(listSkins).mockReturnValue(new Promise<UserContentItem[]>(() => {}))
    const wrapper = mountSettings()
    await nextTick()
    await flushPromises()

    expect(wrapper.text()).toContain('Загрузка скина')
    expect(skinViewerOf(wrapper)).toBeNull()
    const skeletons = wrapper.findAll('.skeleton')
    expect(skeletons.length).toBeGreaterThan(0)
    for (const skeleton of skeletons) {
      const hidden = skeleton.attributes('aria-hidden') === 'true'
        || skeleton.element.closest('[aria-hidden="true"]') !== null
      expect(hidden).toBe(true)
    }
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
  })

  it('TC-9: shows the list error with a retry and reloads the list on retry', async () => {
    vi.mocked(listSkins)
      .mockRejectedValueOnce(new Error('нет сети'))
      .mockResolvedValueOnce([makeSkin(1, 'Tekina-summer.png', true)])
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(wrapper.find('[role="alert"]').exists()).toBe(true))

    const error = wrapper.find('[role="alert"]')
    expect(error.text()).toContain('Не удалось загрузить список скинов')
    expect(error.text()).toContain('Повторить')
    expect(wrapper.find('.viewer-3d').exists()).toBe(true)

    await buttonByText(error, 'Повторить').trigger('click')
    await vi.waitFor(() => expect(wrapper.text()).toContain('Tekina-summer.png'))
    expect(vi.mocked(listSkins)).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  })

  it('does not mount the viewer while the skin tab is inactive', async () => {
    mounted = mount(SkinSettings, {
      props: { active: false },
      attachTo: document.body,
      global: { stubs: { SkinViewer: skinViewerStub } },
    })
    await flushPromises()

    expect(mounted.find('.skin-viewer__canvas').exists()).toBe(false)
    expect(mounted.find('[aria-label="Просмотр скина"]').exists()).toBe(false)
  })

  it('TC-9: shows the empty list text and the first-skin hint', async () => {
    vi.mocked(listSkins).mockResolvedValue([])
    const wrapper = mountSettings()
    await vi.waitFor(() => expect(wrapper.text()).toContain('Загруженных скинов пока нет'))

    expect(wrapper.text()).toContain('Загрузите первый скин')
    expect(wrapper.find('.viewer-3d').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Загрузить скин').exists()).toBe(true)
  })
})
