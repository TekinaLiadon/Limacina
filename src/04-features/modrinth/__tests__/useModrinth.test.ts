import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import {
  modrinthCheckUpdates,
  modrinthInstall,
  modrinthInstalled,
  modrinthProject,
  modrinthSearch,
  modrinthUninstall,
  openModsFolder,
} from '@/06-shared/api'
import {
  useCoreStore,
  useModrinthUpdatesStore,
} from '@/05-entities'
import type {
  ModrinthInstallResult,
  ModrinthInstalledMod,
  ModrinthProjectDetails,
  ModrinthSearchHit,
  ModrinthSearchResult,
  ModrinthUpdateCheck,
} from '@/06-shared'
import { fetchModrinthProjectDetails, PAGE_SIZE, useModrinth } from '../useModrinth'
import { setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  modrinthSearch: vi.fn(),
  modrinthProject: vi.fn(),
  modrinthInstalled: vi.fn(),
  modrinthCheckUpdates: vi.fn(),
  modrinthInstall: vi.fn(),
  modrinthUninstall: vi.fn(),
  openModsFolder: vi.fn(),
}))

const makeHit = (id: string): ModrinthSearchHit => ({
  project_id: id,
  project_type: 'mod',
  slug: id,
  author: null,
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
})

const makeResult = (overrides: Partial<ModrinthSearchResult> = {}): ModrinthSearchResult => ({
  hits: [],
  total: 0,
  offset: 0,
  limit: PAGE_SIZE,
  version_numbers: {},
  version_numbers_failed: false,
  ...overrides,
})

const makeInstalled = (id: string, overrides: Partial<ModrinthInstalledMod> = {}): ModrinthInstalledMod => ({
  project_id: id,
  slug: id,
  title: id,
  icon_url: null,
  filename: `${id}.jar`,
  version_number: '1.0.0',
  sha1: 'deadbeef',
  ...overrides,
})

describe('useModrinth', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.mocked(modrinthSearch).mockReset()
    vi.mocked(modrinthProject).mockReset()
    vi.mocked(modrinthInstalled).mockReset()
    vi.mocked(modrinthCheckUpdates).mockReset()
    vi.mocked(modrinthInstall).mockReset()
    vi.mocked(modrinthUninstall).mockReset()
    vi.mocked(openModsFolder).mockReset()
    vi.spyOn(console, 'error').mockImplementation(() => {})
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('applies the search result and derives pagination', async () => {
    vi.mocked(modrinthSearch).mockResolvedValue(
      makeResult({ hits: [makeHit('a')], total: PAGE_SIZE + 5, version_numbers: { a: '2.0' } }),
    )
    const mods = useModrinth()

    await mods.search()

    expect(modrinthSearch).toHaveBeenCalledWith({
      query: '',
      index: 'relevance',
      categories: [],
      offset: 0,
    })
    expect(mods.hits.value).toHaveLength(1)
    expect(mods.total.value).toBe(PAGE_SIZE + 5)
    expect(mods.totalPages.value).toBe(2)
    expect(mods.currentPage.value).toBe(1)
    expect(mods.versionNumbers.value).toEqual({ a: '2.0' })
    expect(mods.isSearching.value).toBe(false)
  })

  it('drops a stale search response after a newer query', async () => {
    let releaseFirst: (result: ModrinthSearchResult) => void = () => {}
    vi.mocked(modrinthSearch)
      .mockImplementationOnce(
        () =>
          new Promise<ModrinthSearchResult>((resolve) => {
            releaseFirst = resolve
          }),
      )
      .mockResolvedValueOnce(makeResult({ hits: [makeHit('fresh')], total: 1 }))
    const mods = useModrinth()

    const first = mods.search()
    const second = mods.search()
    await second
    releaseFirst(makeResult({ hits: [makeHit('stale')], total: 99 }))
    await first

    expect(mods.hits.value.map((hit) => hit.project_id)).toEqual(['fresh'])
    expect(mods.total.value).toBe(1)
    expect(mods.isSearching.value).toBe(false)
  })

  it('surfaces the search error', async () => {
    vi.mocked(modrinthSearch).mockRejectedValue(new Error('rate limited'))
    const mods = useModrinth()

    await mods.search()

    expect(mods.searchError.value).toBe('rate limited')
    expect(mods.isSearching.value).toBe(false)
  })

  it('clamps the requested page into the available range', async () => {
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult({ total: PAGE_SIZE * 3, hits: [makeHit('a')] }))
    const mods = useModrinth()

    await mods.loadPage(0)
    expect(modrinthSearch).toHaveBeenLastCalledWith(expect.objectContaining({ offset: 0 }))

    await mods.loadPage(2)
    expect(modrinthSearch).toHaveBeenLastCalledWith(expect.objectContaining({ offset: PAGE_SIZE }))
    expect(mods.currentPage.value).toBe(2)

    await mods.loadPage(99)
    expect(modrinthSearch).toHaveBeenLastCalledWith(expect.objectContaining({ offset: PAGE_SIZE * 2 }))
    expect(mods.currentPage.value).toBe(3)
  })

  it('reloads the last available page when the resolved search leaves the page empty', async () => {
    vi.mocked(modrinthSearch)
      .mockResolvedValueOnce(makeResult({ total: PAGE_SIZE * 5, hits: [makeHit('seed')] }))
      .mockResolvedValueOnce(makeResult({ hits: [], total: PAGE_SIZE + 5 }))
      .mockResolvedValueOnce(makeResult({ hits: [makeHit('a')], total: PAGE_SIZE + 5 }))
    const mods = useModrinth()
    await mods.search()
    vi.mocked(modrinthSearch).mockClear()

    await mods.loadPage(3)

    expect(modrinthSearch).toHaveBeenCalledTimes(2)
    expect(modrinthSearch).toHaveBeenNthCalledWith(1, expect.objectContaining({ offset: PAGE_SIZE * 2 }))
    expect(modrinthSearch).toHaveBeenNthCalledWith(2, expect.objectContaining({ offset: PAGE_SIZE }))
    expect(mods.currentPage.value).toBe(2)
    expect(mods.hits.value.map((hit) => hit.project_id)).toEqual(['a'])
  })

  it('stops the out-of-range recovery when the last page is empty as well', async () => {
    vi.mocked(modrinthSearch)
      .mockResolvedValueOnce(makeResult({ total: PAGE_SIZE * 5, hits: [makeHit('seed')] }))
      .mockResolvedValue(makeResult({ hits: [], total: PAGE_SIZE + 5 }))
    const mods = useModrinth()
    await mods.search()
    vi.mocked(modrinthSearch).mockClear()

    await mods.loadPage(3)

    expect(modrinthSearch).toHaveBeenCalledTimes(2)
    expect(mods.currentPage.value).toBe(2)
  })

  it('replaces the catalog versions with each search instead of accumulating them', async () => {
    vi.mocked(modrinthSearch)
      .mockResolvedValueOnce(makeResult({ hits: [makeHit('a')], version_numbers: { a: '2.0' } }))
      .mockResolvedValueOnce(makeResult({ hits: [makeHit('b')], version_numbers: { b: '1.0' } }))
    const mods = useModrinth()

    await mods.search()
    await mods.search()

    expect(mods.versionNumbers.value).toEqual({ b: '1.0' })
  })

  it('flags failed version numbers separately from the search results', async () => {
    vi.mocked(modrinthSearch)
      .mockResolvedValueOnce(makeResult({ version_numbers_failed: true }))
      .mockResolvedValueOnce(makeResult())
    const mods = useModrinth()

    await mods.search()
    expect(mods.searchVersionsFailed.value).toBe(true)
    expect(mods.searchError.value).toBe('')

    await mods.search()
    expect(mods.searchVersionsFailed.value).toBe(false)
  })

  it('loads the installed list and reports load failures', async () => {
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('sodium')])
    const mods = useModrinth()

    await mods.loadInstalled()
    expect(mods.installed.value).toHaveLength(1)
    expect(mods.installedIds.value.has('sodium')).toBe(true)

    vi.mocked(modrinthInstalled).mockRejectedValue(new Error('denied'))
    await mods.loadInstalled()
    expect(mods.installedError.value).toBe('denied')
  })

  it('collects available updates and skips checked mods without one', async () => {
    vi.mocked(modrinthCheckUpdates).mockResolvedValue([
      { project_id: 'a', current_version: '1.0', available_version: '2.0' },
      { project_id: 'b', current_version: '1.0', available_version: null },
    ])
    const mods = useModrinth()

    await mods.checkForUpdates()

    expect(mods.updates.value).toEqual({ a: '2.0' })
    expect(mods.isCheckingUpdates.value).toBe(false)
  })

  it('TC-18: writes the number of available updates into the updates store', async () => {
    vi.mocked(modrinthCheckUpdates).mockResolvedValue([
      { project_id: 'a', current_version: '1.0', available_version: '2.0' },
      { project_id: 'b', current_version: '1.0', available_version: null },
      { project_id: 'c', current_version: '1.0', available_version: '3.0' },
    ])
    const mods = useModrinth()
    const updatesStore = useModrinthUpdatesStore()

    await mods.checkForUpdates()

    expect(updatesStore.updateCount).toBe(2)

    vi.mocked(modrinthCheckUpdates).mockResolvedValue([
      { project_id: 'a', current_version: '1.0', available_version: null },
    ])
    await mods.checkForUpdates()
    expect(updatesStore.updateCount).toBe(0)
  })

  it('TC-18: recalculates the updates store after install and uninstall', async () => {
    vi.mocked(modrinthCheckUpdates).mockResolvedValue([
      { project_id: 'a', current_version: '1.0', available_version: '2.0' },
      { project_id: 'b', current_version: '1.0', available_version: '3.0' },
    ])
    const mods = useModrinth()
    const updatesStore = useModrinthUpdatesStore()
    await mods.checkForUpdates()
    expect(updatesStore.updateCount).toBe(2)

    vi.mocked(modrinthInstall).mockResolvedValue({ installed: ['a'], skipped: [] })
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('a')])
    await mods.install('a')
    expect(updatesStore.updateCount).toBe(1)

    vi.mocked(modrinthUninstall).mockResolvedValue(undefined)
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    await mods.uninstall('b')
    expect(updatesStore.updateCount).toBe(0)
  })

  it('TC-18: resets the updates store on a project switch', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'old')
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const mods = useModrinth()
    const updatesStore = useModrinthUpdatesStore()
    updatesStore.setCount('old', 3)
    expect(updatesStore.updateCount).toBe(3)
    mods.updates.value = { a: '2.0' }

    setProjectScope(core, 'new')
    await nextTick()
    await vi.waitFor(() => expect(modrinthInstalled).toHaveBeenCalledTimes(1))

    expect(updatesStore.updateCount).toBe(0)
    expect(mods.updates.value).toEqual({})
  })

  it('TC-4: restarts search from the first page when sort or categories change', async () => {
    vi.mocked(modrinthSearch).mockResolvedValue(
      makeResult({ hits: [makeHit('sodium')], total: PAGE_SIZE * 3 }),
    )
    const mods = useModrinth()
    await mods.search()
    await mods.loadPage(2)
    expect(mods.currentPage.value).toBe(2)
    vi.mocked(modrinthSearch).mockClear()

    mods.sort.value = 'downloads'
    await vi.waitFor(() => expect(modrinthSearch).toHaveBeenCalledTimes(1))
    expect(modrinthSearch).toHaveBeenLastCalledWith({
      query: '',
      index: 'downloads',
      categories: [],
      offset: 0,
    })
    expect(mods.currentPage.value).toBe(1)
    vi.mocked(modrinthSearch).mockClear()

    mods.categories.value = ['optimization']
    await vi.waitFor(() => expect(modrinthSearch).toHaveBeenCalledTimes(1))
    expect(modrinthSearch).toHaveBeenLastCalledWith({
      query: '',
      index: 'downloads',
      categories: ['optimization'],
      offset: 0,
    })
  })

  it('reports the update-check failure', async () => {
    vi.mocked(modrinthCheckUpdates).mockRejectedValue(new Error('offline'))
    const mods = useModrinth()

    await mods.checkForUpdates()

    expect(mods.actionError.value).toBe('offline')
  })

  it('installs a mod and reloads the installed list clearing its update badge', async () => {
    vi.mocked(modrinthInstall).mockResolvedValue({ installed: ['a'], skipped: [] })
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('a', { version_number: '2.0.0' })])
    const mods = useModrinth()
    mods.updates.value = { a: '2.0', b: '3.0' }

    const installed = await mods.install('a')

    expect(installed).toBe(true)
    expect(modrinthInstall).toHaveBeenCalledWith('a', undefined)
    expect(modrinthInstalled).toHaveBeenCalledTimes(1)
    expect(mods.installed.value).toHaveLength(1)
    expect(mods.installed.value[0]?.version_number).toBe('2.0.0')
    expect(mods.updates.value).toEqual({ b: '3.0' })
    expect(mods.installingId.value).toBeNull()
  })

  it('installs a pinned version passing its id to the api', async () => {
    vi.mocked(modrinthInstall).mockResolvedValue({ installed: ['a'], skipped: [] })
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('a')])
    const mods = useModrinth()
    mods.updates.value = { a: '2.0' }

    const installed = await mods.install('a', 'v-old')

    expect(installed).toBe(true)
    expect(modrinthInstall).toHaveBeenCalledWith('a', 'v-old')
    expect(mods.installed.value).toHaveLength(1)
    expect(mods.updates.value).toEqual({})
    expect(mods.installingId.value).toBeNull()
  })

  it('keeps the action error when a pinned version install fails', async () => {
    vi.mocked(modrinthInstall).mockRejectedValue(new Error('версия несовместима с профилем'))
    const mods = useModrinth()

    const installed = await mods.install('a', 'v-old')

    expect(installed).toBe(false)
    expect(modrinthInstall).toHaveBeenCalledWith('a', 'v-old')
    expect(mods.actionError.value).toBe('версия несовместима с профилем')
    expect(mods.installingId.value).toBeNull()
  })

  it('rejects a version install while another install is running', async () => {
    let releaseInstall: (result: ModrinthInstallResult) => void = () => {}
    vi.mocked(modrinthInstall).mockImplementation(
      () =>
        new Promise<ModrinthInstallResult>((resolve) => {
          releaseInstall = resolve
        }),
    )
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('a')])
    const mods = useModrinth()

    const first = mods.install('a')
    const pinned = await mods.install('b', 'v-1')

    expect(pinned).toBe(false)
    expect(modrinthInstall).toHaveBeenCalledTimes(1)
    expect(mods.installingId.value).toBe('a')

    releaseInstall({ installed: ['a'], skipped: [] })
    await first
    expect(mods.installingId.value).toBeNull()
  })

  it('keeps the action error when the install fails', async () => {
    vi.mocked(modrinthInstall).mockRejectedValue(new Error('no space'))
    const mods = useModrinth()

    const installed = await mods.install('a')

    expect(installed).toBe(false)
    expect(mods.actionError.value).toBe('no space')
    expect(mods.installingId.value).toBeNull()
  })

  it('keeps the install successful when the installed-list refresh fails after it', async () => {
    vi.mocked(modrinthInstall).mockResolvedValue({ installed: ['a'], skipped: [] })
    vi.mocked(modrinthInstalled).mockRejectedValue(new Error('refresh failed'))
    const mods = useModrinth()
    mods.updates.value = { a: '2.0' }

    const installed = await mods.install('a')

    expect(installed).toBe(true)
    expect(mods.actionError.value).toBe('')
    expect(mods.installedError.value).toBe('refresh failed')
    expect(mods.updates.value).toEqual({})
    expect(mods.installingId.value).toBeNull()
  })

  it('uninstalls a mod and clears its pending update', async () => {
    vi.mocked(modrinthUninstall).mockResolvedValue(undefined)
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    const mods = useModrinth()
    mods.updates.value = { a: '2.0', b: '3.0' }

    const uninstalled = await mods.uninstall('a')

    expect(uninstalled).toBe(true)
    expect(modrinthUninstall).toHaveBeenCalledWith('a')
    expect(mods.updates.value).toEqual({ b: '3.0' })
    expect(mods.installed.value).toHaveLength(0)
  })

  it('reports the uninstall failure', async () => {
    vi.mocked(modrinthUninstall).mockRejectedValue(new Error('locked'))
    const mods = useModrinth()
    mods.updates.value = { a: '2.0' }

    const uninstalled = await mods.uninstall('a')

    expect(uninstalled).toBe(false)
    expect(mods.actionError.value).toBe('locked')
    expect(mods.updates.value).toEqual({ a: '2.0' })
  })

  it('rejects a parallel install while another install is running', async () => {
    let releaseInstall: (result: ModrinthInstallResult) => void = () => {}
    vi.mocked(modrinthInstall).mockImplementation(
      () =>
        new Promise<ModrinthInstallResult>((resolve) => {
          releaseInstall = resolve
        }),
    )
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('a')])
    const mods = useModrinth()

    const first = mods.install('a')
    const second = await mods.install('b')

    expect(second).toBe(false)
    expect(modrinthInstall).toHaveBeenCalledTimes(1)
    expect(mods.installingId.value).toBe('a')

    releaseInstall({ installed: ['a'], skipped: [] })
    await first
    expect(mods.installingId.value).toBeNull()
  })

  it('rejects an uninstall while an install is running and keeps the flag', async () => {
    let releaseInstall: (result: ModrinthInstallResult) => void = () => {}
    vi.mocked(modrinthInstall).mockImplementation(
      () =>
        new Promise<ModrinthInstallResult>((resolve) => {
          releaseInstall = resolve
        }),
    )
    const mods = useModrinth()

    const first = mods.install('a')
    const uninstalled = await mods.uninstall('b')

    expect(uninstalled).toBe(false)
    expect(modrinthUninstall).not.toHaveBeenCalled()
    expect(mods.installingId.value).toBe('a')

    releaseInstall({ installed: ['a'], skipped: [] })
    await first
    expect(mods.installingId.value).toBeNull()
  })

  it('rejects further actions while an uninstall is running', async () => {
    let releaseUninstall: () => void = () => {}
    vi.mocked(modrinthUninstall).mockImplementation(
      () =>
        new Promise<void>((resolve) => {
          releaseUninstall = resolve
        }),
    )
    const mods = useModrinth()
    mods.updates.value = { a: '2.0' }

    const first = mods.uninstall('a')
    expect(await mods.install('b')).toBe(false)
    expect(await mods.uninstall('c')).toBe(false)
    expect(modrinthInstall).not.toHaveBeenCalled()
    expect(modrinthUninstall).toHaveBeenCalledTimes(1)
    expect(mods.installingId.value).toBe('a')

    releaseUninstall()
    await first
    expect(mods.installingId.value).toBeNull()
  })

  it('opens the mods folder without touching the action error', async () => {
    vi.mocked(openModsFolder).mockResolvedValue(undefined)
    const mods = useModrinth()

    await mods.openFolder()

    expect(openModsFolder).toHaveBeenCalledTimes(1)
    expect(mods.isOpeningFolder.value).toBe(false)
    expect(mods.actionError.value).toBe('')
  })

  it('reports the open-folder failure in the action error', async () => {
    vi.mocked(openModsFolder).mockRejectedValue(new Error('проводник недоступен'))
    const mods = useModrinth()

    await mods.openFolder()

    expect(mods.actionError.value).toBe('проводник недоступен')
    expect(mods.isOpeningFolder.value).toBe(false)
  })

  it('keeps the open-folder error of the old project out of the new one', async () => {
    let rejectOpen: (reason?: unknown) => void = () => {}
    vi.mocked(openModsFolder).mockImplementationOnce(
      () =>
        new Promise<void>((_resolve, reject) => {
          rejectOpen = reject
        }),
    )
    const coreStore = useCoreStore()
    setProjectScope(coreStore, 'first')
    const mods = useModrinth()

    const pending = mods.openFolder()
    setProjectScope(coreStore, 'second')
    rejectOpen(new Error('старая ошибка'))
    await pending

    expect(mods.actionError.value).toBe('')
  })

  it('ignores a repeated click while the folder is opening', async () => {
    let releaseOpen: () => void = () => {}
    vi.mocked(openModsFolder).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseOpen = resolve
        }),
    )
    const mods = useModrinth()

    const first = mods.openFolder()
    const second = mods.openFolder()
    expect(mods.isOpeningFolder.value).toBe(true)
    releaseOpen()
    await Promise.all([first, second])

    expect(openModsFolder).toHaveBeenCalledTimes(1)
    expect(mods.isOpeningFolder.value).toBe(false)
  })

  it('fetches the project details for the popup without a composable instance', async () => {
    const details = { project: { id: 'a' }, versions: [] } as never
    vi.mocked(modrinthProject).mockResolvedValue(details)

    await fetchModrinthProjectDetails('a')

    expect(modrinthProject).toHaveBeenCalledWith('a')
  })

  it('opens the details popup and loads the project details', async () => {
    const details = { project: { id: 'a' }, versions: [] } as never
    vi.mocked(modrinthProject).mockResolvedValue(details)
    const mods = useModrinth()

    mods.openDetails(makeHit('a'))

    expect(mods.isPopupVisible.value).toBe(true)
    expect(mods.activeHit.value?.project_id).toBe('a')
    expect(mods.isPopupLoading.value).toBe(true)

    await vi.waitFor(() => expect(mods.popupDetails.value).toStrictEqual(details))
    expect(mods.isPopupLoading.value).toBe(false)
    expect(mods.popupError.value).toBe('')
  })

  it('closes the popup without wiping the loaded details', async () => {
    const details = { project: { id: 'a' }, versions: [] } as never
    vi.mocked(modrinthProject).mockResolvedValue(details)
    const mods = useModrinth()
    mods.openDetails(makeHit('a'))
    await vi.waitFor(() => expect(mods.popupDetails.value).toStrictEqual(details))

    mods.closeDetails()

    expect(mods.isPopupVisible.value).toBe(false)
    expect(mods.popupDetails.value).toStrictEqual(details)
  })

  it('surfaces the details error in the popup', async () => {
    vi.mocked(modrinthProject).mockRejectedValue(new Error('api недоступен'))
    const mods = useModrinth()

    mods.openDetails(makeHit('a'))

    await vi.waitFor(() => expect(mods.popupError.value).toBe('api недоступен'))
    expect(mods.isPopupLoading.value).toBe(false)
    expect(mods.popupDetails.value).toBeNull()
  })

  it('drops the stale details response after another hit opens', async () => {
    const firstDetails = { project: { id: 'first' }, versions: [] } as never
    const secondDetails = { project: { id: 'second' }, versions: [] } as never
    let releaseFirst: (details: ModrinthProjectDetails) => void = () => {}
    vi.mocked(modrinthProject)
      .mockImplementationOnce(
        () =>
          new Promise<ModrinthProjectDetails>((resolve) => {
            releaseFirst = resolve
          }),
      )
      .mockResolvedValueOnce(secondDetails)
    const mods = useModrinth()

    mods.openDetails(makeHit('first'))
    mods.openDetails(makeHit('second'))
    await vi.waitFor(() => expect(mods.popupDetails.value).toStrictEqual(secondDetails))

    releaseFirst(firstDetails)
    await vi.waitFor(() => expect(mods.isPopupLoading.value).toBe(false))

    expect(mods.popupDetails.value).toStrictEqual(secondDetails)
    expect(mods.popupError.value).toBe('')
  })

  it('resets the popup state when the project switches', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'old')
    vi.mocked(modrinthProject).mockImplementation(() => new Promise(() => {}))
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const mods = useModrinth()

    mods.openDetails(makeHit('a'))
    expect(mods.isPopupVisible.value).toBe(true)

    setProjectScope(core, 'new')
    await nextTick()

    expect(mods.isPopupVisible.value).toBe(false)
    expect(mods.activeHit.value).toBeNull()
    expect(mods.popupDetails.value).toBeNull()
    expect(mods.isPopupLoading.value).toBe(false)
    expect(mods.popupError.value).toBe('')
  })

  it('reloads the tab state when the project switches', async () => {
    vi.mocked(modrinthInstalled).mockResolvedValue([makeInstalled('fresh')])
    vi.mocked(modrinthSearch).mockResolvedValue(
      makeResult({ hits: [makeHit('fresh')], version_numbers: { fresh: '2.0' } }),
    )
    const core = useCoreStore()
    setProjectScope(core, 'old')
    const mods = useModrinth()

    await mods.search()
    mods.query.value = 'sodium'
    mods.categories.value = ['utility']
    mods.updates.value = { stale: '9.9' }
    vi.mocked(modrinthInstalled).mockClear()
    vi.mocked(modrinthSearch).mockClear()

    setProjectScope(core, 'new')
    await nextTick()
    await vi.waitFor(() => expect(modrinthInstalled).toHaveBeenCalledTimes(1))

    expect(modrinthSearch).toHaveBeenCalledWith({
      query: '',
      index: 'relevance',
      categories: [],
      offset: 0,
    })
    expect(mods.query.value).toBe('')
    expect(mods.categories.value).toEqual([])
    expect(mods.updates.value).toEqual({})
    expect(mods.versionNumbers.value).toEqual({ fresh: '2.0' })
    expect(mods.installed.value.map((mod) => mod.project_id)).toEqual(['fresh'])
  })

  it('runs a single search when a project switch also resets the filters', async () => {
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult({ hits: [makeHit('fresh')] }))
    const core = useCoreStore()
    setProjectScope(core, 'old')
    const mods = useModrinth()
    await mods.search()
    vi.mocked(modrinthSearch).mockClear()

    mods.sort.value = 'downloads'
    mods.categories.value = ['utility']
    await nextTick()
    expect(modrinthSearch).toHaveBeenCalledTimes(1)
    vi.mocked(modrinthSearch).mockClear()

    setProjectScope(core, 'new')
    await nextTick()
    await vi.waitFor(() => expect(modrinthSearch).toHaveBeenCalledTimes(1))

    expect(modrinthSearch).toHaveBeenCalledWith({
      query: '',
      index: 'relevance',
      categories: [],
      offset: 0,
    })
  })

  it('keeps the single project-switch search when the filters are already fresh', async () => {
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const core = useCoreStore()
    setProjectScope(core, 'old')
    const mods = useModrinth()
    await mods.search()
    vi.mocked(modrinthSearch).mockClear()

    setProjectScope(core, 'new')
    await nextTick()
    await vi.waitFor(() => expect(modrinthSearch).toHaveBeenCalledTimes(1))

    expect(modrinthSearch).toHaveBeenCalledWith(expect.objectContaining({ offset: 0 }))
  })

  it('keeps the tab state when the project name is emptied', async () => {
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult({ hits: [makeHit('a')] }))
    const core = useCoreStore()
    setProjectScope(core, 'old')
    const mods = useModrinth()

    await mods.search()
    vi.mocked(modrinthInstalled).mockClear()
    vi.mocked(modrinthSearch).mockClear()

    setProjectScope(core, '')
    await nextTick()

    expect(modrinthInstalled).not.toHaveBeenCalled()
    expect(modrinthSearch).not.toHaveBeenCalled()
    expect(mods.query.value).toBe('')
    expect(mods.hits.value).toHaveLength(1)
  })

  it('drops the stale update-check response after a project switch', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'old')
    let releaseChecks: (checks: ModrinthUpdateCheck[]) => void = () => {}
    vi.mocked(modrinthCheckUpdates).mockImplementationOnce(
      () =>
        new Promise<ModrinthUpdateCheck[]>((resolve) => {
          releaseChecks = resolve
        }),
    )
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const mods = useModrinth()

    const pending = mods.checkForUpdates()
    expect(mods.isCheckingUpdates.value).toBe(true)

    setProjectScope(core, 'new')
    await nextTick()
    releaseChecks([{ project_id: 'a', current_version: '1.0', available_version: '2.0' }])
    await pending

    expect(mods.updates.value).toEqual({})
    expect(mods.isCheckingUpdates.value).toBe(false)
    expect(mods.actionError.value).toBe('')
  })

  it('clears the installing flag and skips the stale install work after a project switch', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'old')
    let releaseInstall: (result: ModrinthInstallResult) => void = () => {}
    vi.mocked(modrinthInstall).mockImplementationOnce(
      () =>
        new Promise<ModrinthInstallResult>((resolve) => {
          releaseInstall = resolve
        }),
    )
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const mods = useModrinth()

    const pending = mods.install('a')
    expect(mods.installingId.value).toBe('a')

    setProjectScope(core, 'new')
    await nextTick()
    expect(mods.installingId.value).toBeNull()

    vi.mocked(modrinthInstalled).mockClear()
    releaseInstall({ installed: ['a'], skipped: [] })
    const installed = await pending

    expect(installed).toBe(false)
    expect(modrinthInstalled).not.toHaveBeenCalled()
    expect(mods.updates.value).toEqual({})
    expect(mods.actionError.value).toBe('')
  })

  it('keeps the failed install error of the old project out of the new one', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'old')
    let failInstall: (error: unknown) => void = () => {}
    vi.mocked(modrinthInstall).mockImplementationOnce(
      () =>
        new Promise<ModrinthInstallResult>((_, reject) => {
          failInstall = reject
        }),
    )
    vi.mocked(modrinthInstalled).mockResolvedValue([])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const mods = useModrinth()

    const pending = mods.install('a')
    setProjectScope(core, 'new')
    await nextTick()

    failInstall(new Error('disk full'))
    const installed = await pending

    expect(installed).toBe(false)
    expect(mods.actionError.value).toBe('')
  })

  it('does not reload the installed list of the old project when a switch interrupts the uninstall', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'old')
    let releaseUninstall: () => void = () => {}
    vi.mocked(modrinthUninstall).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseUninstall = resolve
        }),
    )
    vi.mocked(modrinthInstalled)
      .mockResolvedValueOnce([makeInstalled('fresh')])
      .mockResolvedValueOnce([makeInstalled('stale')])
    vi.mocked(modrinthSearch).mockResolvedValue(makeResult())
    const mods = useModrinth()
    mods.updates.value = { a: '2.0' }

    const pending = mods.uninstall('a')
    setProjectScope(core, 'new')
    await nextTick()
    await vi.waitFor(() => expect(mods.installed.value.map((mod) => mod.project_id)).toEqual(['fresh']))

    releaseUninstall()
    await pending

    expect(mods.installed.value.map((mod) => mod.project_id)).toEqual(['fresh'])
    expect(mods.updates.value).toEqual({})
    expect(mods.actionError.value).toBe('')
  })
})
