import { computed, ref, watch } from 'vue'
import {
  modrinthSearch,
  modrinthProject,
  modrinthInstalled,
  modrinthCheckUpdates,
  modrinthInstall,
  modrinthUninstall,
  openModsFolder,
} from '@/06-shared/api'
import {
  captureProjectScope,
  runScopedAction,
  useAsyncRaceGuard,
  type DropdownOption,
  type PluralForms,
  type ModrinthInstallResult,
  type ModrinthInstalledMod,
  type ModrinthProjectDetails,
  type ModrinthSearchHit,
  type ModrinthSearchResult,
  type ModrinthUpdateCheck,
} from '@/06-shared'
import {
  useCoreStore,
  useModrinthUpdatesStore,
} from '@/05-entities'

interface ModrinthCategory extends DropdownOption {
  filterable: boolean
}

export const MODRINTH_BASE_URL = 'https://modrinth.com'

export const MODRINTH_DOWNLOAD_FORMS: PluralForms = { one: 'загрузка', few: 'загрузки', many: 'загрузок' }

export const MODRINTH_FOLLOW_FORMS: PluralForms = { one: 'подписчик', few: 'подписчика', many: 'подписчиков' }

export const MODRINTH_SORTS: DropdownOption[] = [
  { value: 'relevance', title: 'По популярности' },
  { value: 'downloads', title: 'По загрузкам' },
  { value: 'follows', title: 'По подпискам' },
  { value: 'newest', title: 'Сначала новые' },
  { value: 'updated', title: 'Недавно обновлённые' },
]

const MODRINTH_CATEGORY_REGISTRY: ModrinthCategory[] = [
  { value: 'adventure', title: 'Приключения', filterable: true },
  { value: 'technology', title: 'Технологии', filterable: true },
  { value: 'magic', title: 'Магия', filterable: true },
  { value: 'utility', title: 'Утилиты', filterable: true },
  { value: 'optimization', title: 'Оптимизация', filterable: true },
  { value: 'worldgen', title: 'Генерация мира', filterable: true },
  { value: 'storage', title: 'Хранение', filterable: true },
  { value: 'food', title: 'Еда', filterable: true },
  { value: 'equipment', title: 'Снаряжение', filterable: true },
  { value: 'game-mechanics', title: 'Игровая механика', filterable: true },
  { value: 'library', title: 'Библиотеки', filterable: true },
  { value: 'cursed', title: 'Проклятое', filterable: false },
  { value: 'decoration', title: 'Декор', filterable: false },
  { value: 'economy', title: 'Экономика', filterable: false },
  { value: 'education', title: 'Обучение', filterable: false },
  { value: 'management', title: 'Управление', filterable: false },
  { value: 'minigame', title: 'Мини-игры', filterable: false },
  { value: 'mobs', title: 'Мобы', filterable: false },
  { value: 'social', title: 'Социальное', filterable: false },
  { value: 'transportation', title: 'Транспорт', filterable: false },
]

export const MODRINTH_CATEGORIES: DropdownOption[] = MODRINTH_CATEGORY_REGISTRY
  .filter((category) => category.filterable)
  .map((category): DropdownOption => ({ value: category.value, title: category.title }))

export const MODRINTH_CATEGORY_LABELS: Record<string, string> = Object.fromEntries(
  MODRINTH_CATEGORY_REGISTRY.map((category) => [category.value, category.title]),
)

export const PAGE_SIZE = 20

export function useModrinth() {
  const coreStore = useCoreStore()
  const updatesStore = useModrinthUpdatesStore()
  const query = ref('')
  const sort = ref('relevance')
  const categories = ref<string[]>([])

  const hits = ref<ModrinthSearchHit[]>([])
  const total = ref(0)
  const versionNumbers = ref<Record<string, string>>({})
  const searchVersionsFailed = ref(false)
  const isSearching = ref(false)
  const searchError = ref('')

  const installed = ref<ModrinthInstalledMod[]>([])
  const isLoadingInstalled = ref(false)
  const updates = ref<Record<string, string>>({})
  const isCheckingUpdates = ref(false)
  const installingId = ref<string | null>(null)
  const isOpeningFolder = ref(false)
  const actionError = ref('')
  const installedError = ref('')

  const activeHit = ref<ModrinthSearchHit | null>(null)
  const isPopupVisible = ref(false)
  const popupDetails = ref<ModrinthProjectDetails | null>(null)
  const isPopupLoading = ref(false)
  const popupError = ref('')
  const detailsGuard = useAsyncRaceGuard()

  const totalPages = computed((): number => Math.max(1, Math.ceil(total.value / PAGE_SIZE)))

  const installedIds = computed((): Set<string> => {
    return new Set(installed.value.map((mod) => mod.project_id))
  })

  const currentPage = ref(1)
  const searchGuard = useAsyncRaceGuard()

  const search = async (newOffset: number = 0): Promise<void> => {
    await runScopedAction({
      guard: searchGuard,
      errorTarget: searchError,
      errorMessage: 'Не удалось выполнить поиск Modrinth',
      busyFlag: isSearching,
      run: (): Promise<ModrinthSearchResult> => modrinthSearch({
        query: query.value,
        index: sort.value,
        categories: categories.value,
        offset: newOffset,
      }),
      apply: async (result: ModrinthSearchResult): Promise<void> => {
        versionNumbers.value = result.version_numbers
        searchVersionsFailed.value = result.version_numbers_failed
        hits.value = result.hits
        total.value = result.total
        const page = Math.floor(newOffset / PAGE_SIZE) + 1
        currentPage.value = page
        if (result.hits.length === 0 && result.total > 0 && page > 1) {
          const lastOffset = Math.floor((result.total - 1) / PAGE_SIZE) * PAGE_SIZE
          if (lastOffset !== newOffset) await search(lastOffset)
        }
      },
    })
  }

  const loadPage = async (page: number): Promise<void> => {
    const clamped = Math.min(Math.max(1, page), totalPages.value)
    await search((clamped - 1) * PAGE_SIZE)
  }

  const installedGuard = useAsyncRaceGuard()

  const loadInstalled = async (): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    await runScopedAction({
      guard: installedGuard,
      scope,
      errorTarget: installedError,
      errorMessage: 'Не удалось загрузить список установленных модов',
      busyFlag: isLoadingInstalled,
      run: (): Promise<ModrinthInstalledMod[]> => modrinthInstalled(),
      apply: (list: ModrinthInstalledMod[]): void => {
        installed.value = list
      },
    })
  }

  const updatesGuard = useAsyncRaceGuard()

  const syncUpdatesCount = (project: string): void => {
    updatesStore.setCount(project, Object.keys(updates.value).length)
  }

  const loadProjectDetails = async (projectId: string): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    popupDetails.value = null
    await runScopedAction({
      guard: detailsGuard,
      scope,
      errorTarget: popupError,
      errorMessage: 'Не удалось загрузить информацию о моде',
      busyFlag: isPopupLoading,
      run: (): Promise<ModrinthProjectDetails> => modrinthProject(projectId),
      apply: (result: ModrinthProjectDetails): void => {
        popupDetails.value = result
      },
    })
  }

  const openDetails = (hit: ModrinthSearchHit): void => {
    activeHit.value = hit
    isPopupVisible.value = true
    void loadProjectDetails(hit.project_id)
  }

  const closeDetails = (): void => {
    isPopupVisible.value = false
  }

  const checkForUpdates = async (): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    await runScopedAction({
      guard: updatesGuard,
      scope,
      errorTarget: actionError,
      errorMessage: 'Не удалось проверить обновления модов',
      busyFlag: isCheckingUpdates,
      run: (): Promise<ModrinthUpdateCheck[]> => modrinthCheckUpdates(),
      apply: (checks: ModrinthUpdateCheck[]): void => {
        const next: Record<string, string> = {}
        for (const check of checks) {
          if (check.available_version !== null) {
            next[check.project_id] = check.available_version
          }
        }
        updates.value = next
        syncUpdatesCount(scope.project)
      },
    })
  }

  const runInstallAction = async <T>(
    projectId: string,
    errorMessage: string,
    run: () => Promise<T>,
    apply: () => Promise<boolean>,
  ): Promise<boolean> => {
    if (installingId.value !== null) return false
    const scope = captureProjectScope((): string => coreStore.currentProject)
    installingId.value = projectId
    return await runScopedAction({
      scope,
      errorTarget: actionError,
      errorMessage,
      cleanup: (): void => {
        if (installingId.value === projectId) installingId.value = null
      },
      run,
      apply,
    }) ?? false
  }

  const install = (projectId: string, versionId?: string): Promise<boolean> => {
    const project = coreStore.currentProject
    return runInstallAction(
      projectId,
      'Не удалось установить мод',
      (): Promise<ModrinthInstallResult> => modrinthInstall(projectId, versionId),
      async (): Promise<boolean> => {
        await loadInstalled()
        const { [projectId]: _resolved, ...rest } = updates.value
        updates.value = rest
        syncUpdatesCount(project)
        return true
      },
    )
  }

  const uninstall = (projectId: string): Promise<boolean> => {
    const project = coreStore.currentProject
    return runInstallAction(
      projectId,
      'Не удалось удалить мод',
      (): Promise<void> => modrinthUninstall(projectId),
      async (): Promise<boolean> => {
        const { [projectId]: _removed, ...rest } = updates.value
        updates.value = rest
        syncUpdatesCount(project)
        await loadInstalled()
        return true
      },
    )
  }

  const openFolder = async (): Promise<void> => {
    if (isOpeningFolder.value) return
    const scope = captureProjectScope((): string => coreStore.currentProject)
    isOpeningFolder.value = true
    await runScopedAction({
      scope,
      errorTarget: actionError,
      errorMessage: 'Не удалось открыть папку модов',
      cleanup: (): void => {
        isOpeningFolder.value = false
      },
      run: (): Promise<void> => openModsFolder(),
    })
  }

  const resetTabState = (): void => {
    searchGuard.cancel()
    installedGuard.cancel()
    updatesGuard.cancel()
    detailsGuard.cancel()
    query.value = ''
    if (sort.value !== 'relevance') sort.value = 'relevance'
    if (categories.value.length > 0) categories.value = []
    hits.value = []
    total.value = 0
    versionNumbers.value = {}
    searchVersionsFailed.value = false
    currentPage.value = 1
    isSearching.value = false
    searchError.value = ''
    installed.value = []
    isLoadingInstalled.value = false
    installingId.value = null
    updates.value = {}
    updatesStore.reset(coreStore.currentProject)
    isCheckingUpdates.value = false
    isOpeningFolder.value = false
    actionError.value = ''
    installedError.value = ''
    activeHit.value = null
    isPopupVisible.value = false
    popupDetails.value = null
    isPopupLoading.value = false
    popupError.value = ''
  }

  watch([sort, categories], (): void => {
    void loadPage(1)
  })

  watch((): string => coreStore.currentProject, (projectName: string): void => {
    if (!projectName) return
    const filtersChanged = sort.value !== 'relevance' || categories.value.length > 0
    resetTabState()
    if (coreStore.isOnlineProject) return
    void loadInstalled()
    if (filtersChanged) return
    void search(0)
  })

  return {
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
  }
}
