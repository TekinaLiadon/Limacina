import { computed, ref, watch, type ComputedRef, type Ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  MIN_MEMORY_MB,
  useCoreStore,
  useNotificationStore,
  useLaunchStore,
  useProjectSettingsStore,
  type ProjectSettingsDraft,
} from '@/05-entities'
import { availableCpuCores as fetchAvailableCpuCores, clearMinecraftConfig, deleteProject, getErrorMessage, getServerConnectUrl, loadSettingsProject, probeJava, refreshManifests, saveSettingsProject, selectJavaFolder as pickJavaFolder } from '@/06-shared/api'
import {
  captureProjectScope,
  copyToClipboard,
  reportError,
  useAsyncAction,
  type ProjectConfig,
} from '@/06-shared'
import { isProjectDeleting, useProjectSwitch } from '@/04-features/project-switch/useProjectSwitch'
import { loadProjectConfig } from './loadProjectConfig'
import { splitJvmArgs, validateJvmArgs } from './jvmPresets'

export function useProjectSettings(): {
  config: ComputedRef<ProjectSettingsDraft>
  project: ComputedRef<ProjectConfig | null>
  isLoaded: ComputedRef<boolean>
  isLoading: ComputedRef<boolean>
  loadError: ComputedRef<string>
  isDirty: ComputedRef<boolean>
  maxMemoryLimit: ComputedRef<number>
  availableCpuCores: Ref<number>
  jvmArgsError: ComputedRef<string>
  isSaving: ComputedRef<boolean>
  isClearingConfig: Ref<boolean>
  isRefreshingManifests: Ref<boolean>
  isDeleting: Ref<boolean>
  canDeleteProject: ComputedRef<boolean>
  serverConnectUrl: Ref<string>
  isLoadingConnectUrl: Ref<boolean>
  selectJavaFolder: () => Promise<void>
  handleSave: () => Promise<void>
  handleClearMinecraftConfig: () => Promise<void>
  handleRefreshManifests: () => Promise<void>
  handleDeleteProject: () => Promise<void>
  handleGetConnectUrl: () => Promise<void>
  handleCopyConnectUrl: () => Promise<void>
  loadConfig: (project: string, force?: boolean) => Promise<void>
  retryLoad: () => Promise<void>} {
  const coreStore = useCoreStore()
  const launchStore = useLaunchStore()
  const notification = useNotificationStore()
  const store = useProjectSettingsStore()
  const router = useRouter()
  const { resetAccountsState, applyProjectSwitch, isSwitching } = useProjectSwitch()

  const project = computed((): ProjectConfig | null => coreStore.projectConfig)
  const config = computed((): ProjectSettingsDraft => store.config)
  const isFieldDirty = (key: Parameters<typeof store.isFieldDirty>[0]): boolean => store.isFieldDirty(key)

  const isLoaded = computed((): boolean => store.isLoaded)
  const isLoading = computed((): boolean => store.isLoading)
  const loadError = computed((): string => store.loadError)
  const isSaving = computed((): boolean => store.isSaving)
  const isDirty = computed((): boolean => store.isDirty)

  const maxMemoryLimit = computed((): number => {
    return Math.max(MIN_MEMORY_MB, coreStore.totalMemoryMb)
  })

  const availableCpuCores = ref<number>(0)
  const loadAvailableCpuCores = async (): Promise<void> => {
    try {
      availableCpuCores.value = await fetchAvailableCpuCores()
    } catch (e: unknown) {
      reportError('Не удалось получить число ядер CPU', e)
      notification.show('Не удалось получить число ядер CPU, доступен только режим «Авто»')
    }
  }
  void loadAvailableCpuCores()

  const jvmArgsError = computed((): string => validateJvmArgs(config.value.jvmArgs))

  const selectJavaFolder = async (): Promise<void> => {
    const selected = await pickJavaFolder()
    if (!selected) return
    try {
      const probe = await probeJava(selected)
      config.value.javaPath = probe.javaPath
      config.value.javaVersion = probe.javaVersion
    } catch (e: unknown) {
      reportError('Не удалось проверить версию Java', e)
      notification.show(getErrorMessage(e))
    }
  }

  const loadConfig = async (projectName: string, force: boolean = false): Promise<void> => {
    await loadProjectConfig(projectName, force)
  }

  const retryLoad = (): Promise<void> => loadConfig(coreStore.currentProject, true)

  const serverConnectUrl = ref<string>('')
  const isLoadingConnectUrl = ref<boolean>(false)

  const reportAndNotify = (message: string) => (e: unknown): void => {
    reportError(message, e)
    notification.show(getErrorMessage(e))
  }

  const connectUrlAction = useAsyncAction(reportAndNotify('Не удалось получить ссылку для подключения'), isLoadingConnectUrl)

  watch((): string => coreStore.currentProject, (projectName: string): void => {
    serverConnectUrl.value = ''
    void loadProjectConfig(projectName)
  }, { immediate: true })

  const handleSave = async (): Promise<void> => {
    if (!isLoaded.value) return
    if (store.isSaving) return
    if (isFieldDirty('jvmArgs') && jvmArgsError.value) {
      notification.show(jvmArgsError.value)
      return
    }
    const scope = captureProjectScope((): string => coreStore.currentProject)
    if (!scope.project) return
    store.startSaving(scope.project)

    try {
      const fresh = await loadSettingsProject(scope.project)
      if (!scope.isCurrent()) return
      const projectConfig: ProjectConfig = {
        ...fresh,
        loaderVersion: isFieldDirty('loaderVersion') ? config.value.loaderVersion || null : fresh.loaderVersion,
        javaPath: isFieldDirty('javaPath') ? config.value.javaPath || null : fresh.javaPath,
        javaVersion: isFieldDirty('javaPath') ? config.value.javaVersion : fresh.javaVersion,
        jvmArgs: isFieldDirty('jvmArgs') ? splitJvmArgs(config.value.jvmArgs) : fresh.jvmArgs,
        minMemory: isFieldDirty('memoryRange') ? `-Xms${config.value.memoryRange[0]}M` : fresh.minMemory,
        maxMemory: isFieldDirty('memoryRange') ? `-Xmx${config.value.memoryRange[1]}M` : fresh.maxMemory,
        cpuCores: isFieldDirty('cpuCores') ? config.value.cpuCores : fresh.cpuCores,
        autoJoinServer: isFieldDirty('autoJoinServer') ? config.value.autoJoinServer : fresh.autoJoinServer,
        optionalMods: isFieldDirty('optionalMods') ? config.value.optionalMods : fresh.optionalMods,
      }
      const saved = await saveSettingsProject(projectConfig)
      if (!scope.isCurrent()) return
      coreStore.setProjectConfig(saved)
      notification.show('Настройки сохранены')
    } catch (e: unknown) {
      reportError('Не удалось сохранить настройки проекта', e)
      notification.show(getErrorMessage(e))
    } finally {
      store.finishSaving(scope.project)
    }
  }

  const handleGetConnectUrl = async (): Promise<void> => {
    if (guardProjectSwitching()) return
    const scope = captureProjectScope((): string => coreStore.currentProject)
    await connectUrlAction.run(async () => {
      const url = await getServerConnectUrl(scope.project)
      if (!scope.isCurrent()) return
      serverConnectUrl.value = url
    })
  }

  const copyConnectUrlAction = useAsyncAction(reportAndNotify('Не удалось скопировать ссылку'))

  const handleCopyConnectUrl = async (): Promise<void> => {
    if (guardProjectSwitching()) return
    if (!serverConnectUrl.value) return
    await copyConnectUrlAction.run(async () => {
      await copyToClipboard(serverConnectUrl.value)
      notification.show('Ссылка скопирована')
    })
  }

  const isClearingConfig = ref<boolean>(false)
  const clearConfigAction = useAsyncAction(reportAndNotify('Не удалось очистить конфиги игры'), isClearingConfig)

  const guardProjectSwitching = (): boolean => {
    if (!isSwitching.value) return false
    notification.show('Дождитесь завершения смены проекта')
    return true
  }

  const handleClearMinecraftConfig = async (): Promise<void> => {
    if (guardProjectSwitching()) return
    const scope = captureProjectScope((): string => coreStore.currentProject)
    const confirmed = await notification.confirm(
      'Удалить папку конфигов игры? При включённом сохранении старых конфигов она будет переименована вместо удаления',
      { tone: 'danger' }
    )
    if (!confirmed) return
    if (!scope.isCurrent()) {
      notification.show('Проект сменился, очистка конфигов отменена')
      return
    }

    await clearConfigAction.run(async () => {
      const message = await clearMinecraftConfig(scope.project)
      notification.show(message)
    })
  }

  const isRefreshingManifests = ref<boolean>(false)
  const manifestsAction = useAsyncAction(reportAndNotify('Не удалось обновить манифесты'), isRefreshingManifests)

  const handleRefreshManifests = async (): Promise<void> => {
    if (guardProjectSwitching()) return
    await manifestsAction.run(async () => {
      const message = await refreshManifests()
      notification.show(message)
    })
  }

  const isDeleting = ref<boolean>(false)
  const deleteAction = useAsyncAction(reportAndNotify('Не удалось удалить проект'), isDeleting)

  const canDeleteProject = computed((): boolean => {
    const { envProjectName } = coreStore
    return envProjectName === '' || envProjectName !== coreStore.currentProject
  })

  const handleDeleteProject = async (): Promise<void> => {
    if (isDeleting.value) return
    const projectName = coreStore.currentProject
    if (!projectName) return
    if (launchStore.gameUsernames.length > 0) {
      notification.show('Нельзя удалить проект, пока запущена игра')
      return
    }
    if (launchStore.isLaunching) {
      notification.show('Дождитесь завершения запуска игры')
      return
    }
    if (guardProjectSwitching()) return

    isProjectDeleting.value = true
    try {
      const scope = captureProjectScope((): string => coreStore.currentProject)
      const confirmed = await notification.confirm(
        `Удалить проект "${projectName}"? Папка с игрой, модами, конфигами и сохранениями будет удалена безвозвратно`,
        { tone: 'danger' }
      )
      if (!confirmed) return
      if (!scope.isCurrent()) {
        notification.show('Проект сменился, удаление отменено')
        return
      }

      await deleteAction.run(async () => {
        coreStore.setLauncherConfig(await deleteProject(scope.project))
        coreStore.dropProjectConfig(scope.project)
        resetAccountsState()
        notification.show('Проект удалён')

        const [first] = coreStore.projects
        if (first === undefined) {
          await router.push({ name: 'AddProfile' })
          return
        }

        const selected = coreStore.currentProject
        const target = coreStore.projects.includes(selected) ? selected : first
        try {
          await applyProjectSwitch(target)
        } catch (e: unknown) {
          reportError('Не удалось переключиться на следующий проект после удаления', e)
          notification.show(getErrorMessage(e))
        }
      })
    } finally {
      isProjectDeleting.value = false
    }
  }

  return {
    config,
    project,
    isLoaded,
    isLoading,
    loadError,
    isDirty,
    maxMemoryLimit,
    availableCpuCores,
    jvmArgsError,
    isSaving,
    isClearingConfig,
    isRefreshingManifests,
    isDeleting,
    canDeleteProject,
    serverConnectUrl,
    isLoadingConnectUrl,
    selectJavaFolder,
    handleSave,
    handleClearMinecraftConfig,
    handleRefreshManifests,
    handleDeleteProject,
    handleGetConnectUrl,
    handleCopyConnectUrl,
    loadConfig,
    retryLoad,
  }
}
