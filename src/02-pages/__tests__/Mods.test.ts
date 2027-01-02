import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, nextTick, ref } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useNotificationStore } from '@/05-entities'
import type {
  ModrinthInstalledMod,
  ModrinthSearchHit,
} from '@/06-shared'
import { ModrinthProjectPopup } from '@/03-widgets'
import type { ModrinthModsetView } from '@/04-features'
import { stubMatchMedia } from '@/test-support/dom'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig } from '@/test-support/projectScope'
import Mods from '../Mods.vue'

const query = ref('')
const sort = ref('relevance')
const categories = ref<string[]>([])
const hits = ref<ModrinthSearchHit[]>([])
const total = ref(0)
const totalPages = ref(1)
const currentPage = ref(1)
const versionNumbers = ref<Record<string, string>>({})
const searchVersionsFailed = ref(false)
const isSearching = ref(false)
const searchError = ref('')
const installed = ref<ModrinthInstalledMod[]>([])
const isLoadingInstalled = ref(false)
const installedIds = computed((): Set<string> => new Set(installed.value.map((mod) => mod.project_id)))
const updates = ref<Record<string, string>>({})
const isCheckingUpdates = ref(false)
const installingId = ref<string | null>(null)
const isOpeningFolder = ref(false)
const actionError = ref('')
const installedError = ref('')
const activeHit = ref<ModrinthSearchHit | null>(null)
const isPopupVisible = ref(false)
const popupDetails = ref(null)
const isPopupLoading = ref(false)
const popupError = ref('')

const search = vi.fn()
const loadPage = vi.fn()
const loadInstalled = vi.fn()
const checkForUpdates = vi.fn()
const install = vi.fn()
const uninstall = vi.fn()
const openFolder = vi.fn()
const openDetails = vi.fn()
const closeDetails = vi.fn()

const isExporting = ref(false)
const modsetPopupVisible = ref(false)
const modsetView = ref<ModrinthModsetView | null>(null)
const modsetExportReport = ref(null)
const modsetImportPreview = ref(null)
const modsetImportReport = ref(null)
const modsetIsBusy = ref(false)
const modsetError = ref('')
const modsetRemoveMissing = ref(true)
const modsetExtraMods = ref<ModrinthInstalledMod[]>([])
const openExport = vi.fn()
const openImport = vi.fn()
const confirmModset = vi.fn()
const closeModset = vi.fn()

vi.mock('@/04-features', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/04-features')>()
  return {
    ...actual,
    useModrinth: () => ({
      query,
      sort,
      categories,
      hits,
      total,
      totalPages,
      currentPage,
      versionNumbers,
      searchVersionsFailed,
      isSearching,
      searchError,
      installed,
      isLoadingInstalled,
      installedIds,
      updates,
      isCheckingUpdates,
      installingId,
      isOpeningFolder,
      actionError,
      installedError,
      activeHit,
      isPopupVisible,
      popupDetails,
      isPopupLoading,
      popupError,
      search,
      loadPage,
      loadInstalled,
      checkForUpdates,
      install,
      uninstall,
      openFolder,
      openDetails,
      closeDetails,
    }),
    useModrinthModset: () => ({
      isPopupVisible: modsetPopupVisible,
      view: modsetView,
      exportReport: modsetExportReport,
      importPreview: modsetImportPreview,
      importReport: modsetImportReport,
      isExporting,
      isConfirming: modsetIsBusy,
      removeMissing: modsetRemoveMissing,
      extraMods: modsetExtraMods,
      actionError: modsetError,
      openExport,
      openImport,
      confirmPopup: confirmModset,
      closePopup: closeModset,
    }),
  }
})

const makeHit = (id: string, overrides: Partial<ModrinthSearchHit> = {}): ModrinthSearchHit => ({
  project_id: id,
  project_type: 'mod',
  slug: id,
  author: 'Автор',
  title: id,
  description: '',
  categories: [],
  downloads: 0,
  follows: 0,
  icon_url: null,
  date_created: null,
  date_modified: null,
  latest_version: null,
  license: null,
  client_side: null,
  server_side: null,
  ...overrides,
})

const makeInstalled = (id: string): ModrinthInstalledMod => ({
  project_id: id,
  slug: id,
  title: id,
  icon_url: null,
  filename: `${id}.jar`,
  version_number: '1.0.0',
  sha1: '0'.repeat(40),
})

const createPiniaFor = (options: { online?: boolean; mcVersion?: string } = {}) => {
  const pinia = createPinia()
  setActivePinia(pinia)
  const core = useCoreStore()
  seedProjectConfig(core, makeProjectConfig({
    online: options.online ?? false,
    mcVersion: options.mcVersion ?? '1.21.4',
  }))
  return pinia
}

const mountMods = (options: { online?: boolean; mcVersion?: string } = {}) => {
  const pinia = createPiniaFor(options)
  return mount(Mods, {
    global: {
      plugins: [pinia],
      stubs: { ModrinthProjectPopup: true, ModrinthModsetPopup: true },
    },
  })
}

const mountModsWithPopup = () => {
  const pinia = createPiniaFor()
  return mount(Mods, {
    global: {
      plugins: [pinia],
      stubs: { ModrinthProjectPopup: true, teleport: true },
    },
  })
}

const viewTab = (wrapper: ReturnType<typeof mountMods>, label: string) =>
  wrapper.findAll('[role="tab"]').find((tab) => tab.text().startsWith(label))

const buttonByText = (wrapper: ReturnType<typeof mountMods>, label: string) =>
  wrapper.findAll('button').find((button) => button.text().trim() === label)

const normalizedText = (wrapper: ReturnType<typeof mountMods>): string =>
  wrapper.text().replace(/\s+/g, ' ').trim()

const deepestWithText = (root: Element, text: string): Element | undefined => {
  const matches = Array.from(root.querySelectorAll('*'))
    .filter((node) => (node.textContent ?? '').replace(/\s+/g, ' ').trim() === text)
  return matches[matches.length - 1]
}

const precedes = (left: Element, right: Element): boolean =>
  Boolean(left.compareDocumentPosition(right) & Node.DOCUMENT_POSITION_FOLLOWING)

describe('Mods', () => {
  beforeEach((): void => {
    setActivePinia(createPinia())
    query.value = ''
    sort.value = 'relevance'
    categories.value = []
    hits.value = [makeHit('sodium')]
    total.value = 1
    totalPages.value = 1
    currentPage.value = 1
    versionNumbers.value = { sodium: '1.0.0' }
    searchVersionsFailed.value = false
    isSearching.value = false
    searchError.value = ''
    installed.value = [makeInstalled('sodium')]
    isLoadingInstalled.value = false
    updates.value = {}
    isCheckingUpdates.value = false
    installingId.value = null
    isOpeningFolder.value = false
    actionError.value = ''
    installedError.value = ''
    activeHit.value = null
    isPopupVisible.value = false
    popupDetails.value = null
    isPopupLoading.value = false
    popupError.value = ''
    search.mockClear()
    loadPage.mockClear()
    loadInstalled.mockClear()
    checkForUpdates.mockClear()
    install.mockClear()
    uninstall.mockClear()
    openFolder.mockClear()
    openDetails.mockClear()
    closeDetails.mockClear()
    openExport.mockClear()
    openImport.mockClear()
    confirmModset.mockClear()
    closeModset.mockClear()
    isExporting.value = false
    modsetPopupVisible.value = false
    modsetView.value = null
    modsetExportReport.value = null
    modsetImportPreview.value = null
    modsetImportReport.value = null
    modsetIsBusy.value = false
    modsetError.value = ''
    modsetRemoveMissing.value = true
    modsetExtraMods.value = []
    stubMatchMedia()
  })

  it('TC-1: opens on the catalog with title, profile hint, view switcher and both lists loaded', () => {
    const wrapper = mountMods({ online: false, mcVersion: '1.21.4' })

    const title = wrapper.findAll('h2').find((heading) => heading.text() === 'Моды')
    expect(title).toBeDefined()
    expect(normalizedText(wrapper)).toContain(
      'Моды Modrinth для одиночного профиля (Minecraft 1.21.4). Требуемые зависимости устанавливаются автоматически.',
    )

    const tabs = wrapper.findAll('[role="tab"]')
    expect(tabs).toHaveLength(2)
    expect(tabs[0]?.text()).toContain('Каталог')
    expect(tabs[0]?.attributes('aria-selected')).toBe('true')
    expect(tabs[1]?.text()).toContain('Установленные')
    expect(tabs[1]?.text().trim().endsWith('1')).toBe(true)
    expect(tabs[1]?.attributes('aria-selected')).toBe('false')

    expect(loadInstalled).toHaveBeenCalledTimes(1)
    const catalogRequested = search.mock.calls.some((call) => call[0] === 0)
      || loadPage.mock.calls.some((call) => call[0] === 1)
    expect(catalogRequested).toBe(true)
    expect(wrapper.find('.modrinth-search').exists()).toBe(true)
    expect(wrapper.find('.modrinth-installed').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-2: builds the catalog panel per frame in order', () => {
    total.value = 128
    const wrapper = mountMods({ online: false, mcVersion: '1.21.4' })
    const root = wrapper.element

    const field = root.querySelector('input[placeholder="Поиск модов Modrinth"]')
    const findButton = deepestWithText(root, 'Найти')
    const sortControl = deepestWithText(root, 'Сортировка: По популярности')
    const categoryControl = deepestWithText(root, 'Категории')
    const found = deepestWithText(root, 'Найдено: 128')

    expect(field).not.toBeNull()
    expect(findButton).toBeDefined()
    expect(sortControl).toBeDefined()
    expect(categoryControl).toBeDefined()
    expect(found).toBeDefined()

    if (field === null || !findButton || !sortControl || !categoryControl || !found) return
    expect(precedes(field, findButton)).toBe(true)
    expect(precedes(findButton, sortControl)).toBe(true)
    expect(precedes(sortControl, categoryControl)).toBe(true)
    expect(precedes(categoryControl, found)).toBe(true)

    wrapper.unmount()
  })

  it('TC-3: updates the query and searches the first page on Enter and on the search button', async () => {
    const wrapper = mountMods()
    const input = wrapper.get('input[placeholder="Поиск модов Modrinth"]')

    await input.setValue('sodium')
    expect(query.value).toBe('sodium')

    loadPage.mockClear()
    await input.trigger('keydown', { key: 'Enter' })
    expect(loadPage).toHaveBeenCalledWith(1)

    await buttonByText(wrapper, 'Найти')?.trigger('click')
    expect(loadPage).toHaveBeenCalledTimes(2)
    expect(loadPage).toHaveBeenLastCalledWith(1)

    wrapper.unmount()
  })

  it('TC-5: routes pagination clicks to loadPage', async () => {
    total.value = 60
    totalPages.value = 3
    currentPage.value = 1
    const wrapper = mountMods()

    const pageTwo = buttonByText(wrapper, '2')
    expect(pageTwo).toBeDefined()
    await pageTwo?.trigger('click')

    expect(loadPage).toHaveBeenCalledWith(2)

    wrapper.unmount()
  })

  it('TC-12: shows the server notice and the header folder action for a server project without modrinth calls', () => {
    const wrapper = mountMods({ online: true, mcVersion: '1.21.4' })
    const text = normalizedText(wrapper)

    expect(wrapper.findAll('h2').some((heading) => heading.text() === 'Моды')).toBe(true)
    expect(text).toContain('Моды серверного профиля приходят с сервера при запуске.')
    expect(text).toContain('Моды серверного профиля')
    expect(text).toContain(
      'Список модов приходит с сервера при запуске. Каталог Modrinth для серверного профиля пока недоступен',
    )

    expect(wrapper.find('[role="tablist"]').exists()).toBe(false)
    expect(wrapper.find('input').exists()).toBe(false)
    expect(wrapper.find('.modrinth-search').exists()).toBe(false)
    expect(wrapper.find('.modrinth-installed').exists()).toBe(false)
    expect(buttonByText(wrapper, 'Найти')).toBeUndefined()
    expect(buttonByText(wrapper, 'Открыть папку модов')).toBeDefined()
    expect(buttonByText(wrapper, 'Проверить обновления')).toBeUndefined()
    expect(buttonByText(wrapper, 'Сохранить набор')).toBeUndefined()
    expect(buttonByText(wrapper, 'Импортировать набор')).toBeUndefined()

    for (const action of [search, loadPage, loadInstalled, checkForUpdates, install, uninstall, openDetails, closeDetails]) {
      expect(action).not.toHaveBeenCalled()
    }

    for (const name of ['ModrinthProjectPopup', 'ModrinthModsetPopup']) {
      const popup = wrapper.findComponent({ name })
      if (popup.exists()) expect(popup.props('visible')).not.toBe(true)
    }

    wrapper.unmount()
  })

  it('opens the mods folder from the header button in every view', async () => {
    const wrapper = mountMods()

    const open = buttonByText(wrapper, 'Открыть папку модов')
    expect(open).toBeDefined()
    await open?.trigger('click')
    expect(openFolder).toHaveBeenCalledTimes(1)

    await viewTab(wrapper, 'Установленные')?.trigger('click')
    const openInstalled = buttonByText(wrapper, 'Открыть папку модов')
    expect(openInstalled).toBeDefined()
    await openInstalled?.trigger('click')
    expect(openFolder).toHaveBeenCalledTimes(2)

    wrapper.unmount()
  })

  it('keeps a single folder action on the installed tab', async () => {
    const wrapper = mountMods()

    await viewTab(wrapper, 'Установленные')?.trigger('click')

    const openButtons = wrapper.findAll('button').filter((node) => node.text().trim() === 'Открыть папку модов')
    expect(openButtons).toHaveLength(1)

    wrapper.unmount()
  })

  it('marks the header folder button busy while the folder opens', () => {
    isOpeningFolder.value = true
    const wrapper = mountMods({ online: true })
    const open = buttonByText(wrapper, 'Открыть папку модов')

    expect(open?.attributes('disabled')).toBeDefined()
    expect(open?.attributes('aria-busy')).toBe('true')

    wrapper.unmount()
  })

  it('TC-12: shows the open-folder failure on the server profile', () => {
    actionError.value = 'Не удалось открыть папку модов'
    const wrapper = mountMods({ online: true })

    const alert = wrapper.findAll('[role="alert"]').find((node) => node.text().includes(actionError.value))
    expect(alert).toBeDefined()

    wrapper.unmount()
  })

  it('TC-14: keeps the search and sort panel while the catalog loads skeletons', () => {
    isSearching.value = true
    hits.value = []
    const wrapper = mountMods()

    expect(wrapper.find('input[placeholder="Поиск модов Modrinth"]').exists()).toBe(true)
    expect(buttonByText(wrapper, 'Найти')).toBeDefined()
    expect(deepestWithText(wrapper.element, 'Сортировка: По популярности')).toBeDefined()
    expect(deepestWithText(wrapper.element, 'Категории')).toBeDefined()
    expect(wrapper.findAll('.modrinth-row')).toHaveLength(6)
    expect(deepestWithText(wrapper.element, 'Ничего не найдено')).toBeUndefined()

    wrapper.unmount()
  })

  it('TC-15: search error banner retries the current page', async () => {
    searchError.value = 'Не удалось выполнить поиск Modrinth'
    currentPage.value = 2
    hits.value = []
    const wrapper = mountMods()

    const alert = wrapper.findAll('[role="alert"]').find((node) => node.text().includes(searchError.value))
    expect(alert).toBeDefined()
    const retry = buttonByText(wrapper, 'Повторить')
    expect(retry).toBeDefined()

    loadPage.mockClear()
    await retry?.trigger('click')

    expect(loadPage).toHaveBeenCalledWith(2)

    wrapper.unmount()
  })

  it('TC-15: action error banner sits above the catalog without a retry button', () => {
    actionError.value = 'Не удалось установить мод'
    const wrapper = mountMods()

    const alert = wrapper.findAll('[role="alert"]').find((node) => node.text().includes(actionError.value))
    expect(alert).toBeDefined()
    expect(buttonByText(wrapper, 'Повторить')).toBeUndefined()
    expect(wrapper.findAll('.modrinth-row')).toHaveLength(1)
    expect(normalizedText(wrapper)).toContain('sodium')

    wrapper.unmount()
  })

  it('TC-15: prints the same loader error from two sources only once', () => {
    const message = 'моды Modrinth требуют загрузчик модов: выберите Fabric, Forge или NeoForge для профиля'
    searchError.value = message
    installedError.value = message

    const wrapper = mountMods()

    const alerts = wrapper.findAll('[role="alert"]').filter((node) => node.text().includes(message))
    expect(alerts).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-16: returns to the catalog from the empty installed state', async () => {
    installed.value = []
    const wrapper = mountMods()
    await viewTab(wrapper, 'Установленные')?.trigger('click')
    await nextTick()

    expect(normalizedText(wrapper)).toContain('Пока ничего не установлено')
    expect(normalizedText(wrapper)).toContain('Найдите моды в каталоге и установите первые')

    const openCatalog = buttonByText(wrapper, 'Открыть каталог')
    expect(openCatalog).toBeDefined()
    await openCatalog?.trigger('click')

    expect(viewTab(wrapper, 'Каталог')?.attributes('aria-selected')).toBe('true')
    expect(wrapper.find('input[placeholder="Поиск модов Modrinth"]').exists()).toBe(true)
    expect(wrapper.find('.modrinth-installed').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-19: switches to the server view and back on project change', async () => {
    const wrapper = mountMods({ online: false })
    const core = useCoreStore()
    expect(wrapper.find('[role="tablist"]').exists()).toBe(true)

    seedProjectConfig(core, makeProjectConfig({ projectName: 'server', online: true, mcVersion: '1.21.4' }))
    await nextTick()

    expect(wrapper.find('[role="tablist"]').exists()).toBe(false)
    expect(wrapper.find('input').exists()).toBe(false)
    expect(normalizedText(wrapper)).toContain('Моды серверного профиля приходят с сервера при запуске.')

    seedProjectConfig(core, makeProjectConfig({ projectName: 'single', online: false, mcVersion: '1.21.4' }))
    await nextTick()

    expect(wrapper.find('[role="tablist"]').exists()).toBe(true)
    expect(wrapper.find('input[placeholder="Поиск модов Modrinth"]').exists()).toBe(true)

    wrapper.unmount()
  })

  it('switches to the installed list and back to the catalog', async () => {
    const wrapper = mountMods()

    await viewTab(wrapper, 'Установленные')?.trigger('click')
    expect(wrapper.find('.modrinth-installed').exists()).toBe(true)
    expect(wrapper.find('.modrinth-search').exists()).toBe(false)

    await viewTab(wrapper, 'Каталог')?.trigger('click')
    expect(wrapper.find('.modrinth-search').exists()).toBe(true)
    expect(wrapper.find('.modrinth-installed').exists()).toBe(false)

    wrapper.unmount()
  })

	  it('retries the installed list load from the error row without leaving the page', async () => {
	    installedError.value = 'Не удалось загрузить список установленных модов'
	    installed.value = []
	    const wrapper = mountMods()
	    await viewTab(wrapper, 'Установленные')?.trigger('click')
	    await nextTick()

	    expect(wrapper.find('.empty-state').exists()).toBe(false)
	    expect(wrapper.find('.load-error-row').exists()).toBe(true)

	    loadInstalled.mockClear()
	    const retry = buttonByText(wrapper, 'Повторить')
	    expect(retry).toBeDefined()
	    await retry?.trigger('click')

	    expect(loadInstalled).toHaveBeenCalledTimes(1)

	    wrapper.unmount()
	  })

	  it('TC-2: retries the installed-list load from the catalog banner without leaving the view', async () => {
	    installedError.value = 'Не удалось загрузить список установленных модов'
	    const wrapper = mountMods()

	    const alert = wrapper.findAll('[role="alert"]').find((node) => node.text().includes(installedError.value))
	    expect(alert).toBeDefined()
	    const retry = buttonByText(wrapper, 'Повторить')
	    expect(retry).toBeDefined()

	    loadInstalled.mockClear()
	    loadPage.mockClear()
	    await retry?.trigger('click')

	    expect(loadInstalled).toHaveBeenCalledTimes(1)
	    expect(loadPage).not.toHaveBeenCalled()
	    expect(viewTab(wrapper, 'Каталог')?.attributes('aria-selected')).toBe('true')
	    expect(wrapper.find('.modrinth-installed').exists()).toBe(false)
	    expect(wrapper.find('input[placeholder="Поиск модов Modrinth"]').exists()).toBe(true)

	    installedError.value = ''
	    installed.value = []
	    await nextTick()

	    const banners = wrapper.findAll('[role="alert"]').filter((node) => node.text().includes('Не удалось загрузить список установленных модов'))
	    expect(banners).toHaveLength(0)
	    const row = wrapper.findComponent({ name: 'ModrinthRow' })
	    expect(row.props('isInstalled')).toBe(false)

	    wrapper.unmount()
	  })

  it('opens the details popup for the catalog row', async () => {
    const wrapper = mountMods()

    const details = buttonByText(wrapper, 'Подробнее')
    expect(details).toBeDefined()
    await details?.trigger('click')

    expect(openDetails).toHaveBeenCalledWith(hits.value[0])

    wrapper.unmount()
  })

  it('installs the version chosen in the popup', async () => {
    const wrapper = mountMods()
    activeHit.value = makeHit('sodium')
    await nextTick()

    wrapper.findComponent(ModrinthProjectPopup).vm.$emit('install-version', 'v-9')
    await nextTick()

    expect(install).toHaveBeenCalledWith('sodium', 'v-9')

    wrapper.unmount()
  })

  it('uninstalls a mod only after the confirmation', async () => {
    const wrapper = mountMods()
    await viewTab(wrapper, 'Установленные')?.trigger('click')

    const notificationStore = useNotificationStore()
    const confirm = vi.spyOn(notificationStore, 'confirm').mockResolvedValue(false)

    const remove = buttonByText(wrapper, 'Удалить')
    expect(remove).toBeDefined()
    await remove?.trigger('click')
    expect(confirm).toHaveBeenCalledWith('Удалить этот мод из профиля?', { tone: 'danger' })
    expect(uninstall).not.toHaveBeenCalled()

    confirm.mockResolvedValue(true)
    await remove?.trigger('click')
    expect(uninstall).toHaveBeenCalledWith('sodium')

    wrapper.unmount()
  })

  it('starts the modset save and import flows from the installed toolbar', async () => {
    const wrapper = mountMods()
    await viewTab(wrapper, 'Установленные')?.trigger('click')

    const saveButton = buttonByText(wrapper, 'Сохранить набор')
    await saveButton?.trigger('click')
    expect(openExport).toHaveBeenCalledTimes(1)

    const importButton = buttonByText(wrapper, 'Импортировать набор')
    await importButton?.trigger('click')
    expect(openImport).toHaveBeenCalledTimes(1)

    expect(saveButton?.attributes('disabled')).toBeUndefined()
    expect(importButton?.attributes('disabled')).toBeUndefined()

    wrapper.unmount()
  })

  it('disables the modset save button while the set is being prepared', async () => {
    const wrapper = mountMods()
    await viewTab(wrapper, 'Установленные')?.trigger('click')

    isExporting.value = true
    await nextTick()

    const saveButton = buttonByText(wrapper, 'Сохранить набор')
    const importButton = buttonByText(wrapper, 'Импортировать набор')
    expect(saveButton?.attributes('disabled')).toBeDefined()
    expect(importButton?.attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('passes extra mods and the cleanup toggle to the modset popup', async () => {
    modsetExtraMods.value = [makeInstalled('old-mod')]
    const wrapper = mountModsWithPopup()
    modsetPopupVisible.value = true
    modsetView.value = 'import-preview'
    await nextTick()

    const popup = wrapper.getComponent({ name: 'ModrinthModsetPopup' })
    expect(popup.props('extraMods')).toEqual([makeInstalled('old-mod')])
    expect(popup.props('removeMissing')).toBe(true)

    popup.vm.$emit('update:removeMissing', false)
    await nextTick()

    expect(modsetRemoveMissing.value).toBe(false)

    wrapper.unmount()
  })
})
