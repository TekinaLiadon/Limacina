import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { objectKeys, type LauncherConfig, type ProjectConfig } from '@/06-shared'

type LauncherConfigPatch = Partial<Omit<LauncherConfig, 'projectNames' | 'currentProject'>>

const SCOPE_FIELDS: ReadonlySet<string> = new Set(['projectNames', 'currentProject'])

function resolveCurrentProject(config: LauncherConfig | null): string {
  if (config === null) return ''
  const { projectNames, currentProject } = config
  if (currentProject !== null && projectNames.includes(currentProject)) return currentProject
  return projectNames[0] ?? ''
}

function launcherSettingsPatch(config: LauncherConfig): LauncherConfigPatch {
  const patch: Record<string, unknown> = {}
  for (const key of objectKeys(config)) {
    if (SCOPE_FIELDS.has(key)) continue
    patch[key] = config[key]
  }
  return patch
}

export const useCoreStore = defineStore('core', () => {
  const isLoading = ref<boolean>(true)
  const launcherName = ref<string>('')
  const defaultParentPath = ref<string>('')
  const launcherConfig = ref<LauncherConfig | null>(null)
  const version = ref<string>('')
  const offlineBuild = ref<boolean>(false)
  const envProjectName = ref<string>('')
  const totalMemoryMb = ref<number>(0)
  const projectConfigs = ref<Record<string, ProjectConfig>>({})
  const pendingCpmProjectPath = ref<string | null>(null)

  const projects = computed<string[]>(() => launcherConfig.value?.projectNames ?? [])
  const currentProject = computed<string>(() => resolveCurrentProject(launcherConfig.value))
  const projectConfig = computed<ProjectConfig | null>(
    () => projectConfigs.value[currentProject.value] ?? null,
  )
  const hasProjects = computed<boolean>(() => projects.value.length > 0)
  const needsOfflineSetup = computed<boolean>(
    () => offlineBuild.value && !hasProjects.value,
  )
  const hasLauncherConfig = computed<boolean>(() => launcherConfig.value !== null)
  const isServerBuild = computed<boolean>(() => !offlineBuild.value)
  const isOfflineProject = computed<boolean>(() => projectConfig.value?.online === false)
  const isOnlineProject = computed<boolean>(() => projectConfig.value?.online === true)

  function setLauncherConfig(config: LauncherConfig | null): void {
    launcherConfig.value = config === null ? null : { ...config, projectNames: [...config.projectNames] }
  }

  function applySavedLauncherConfig(config: LauncherConfig): void {
    if (launcherConfig.value === null) {
      setLauncherConfig(config)
      return
    }

    patchLauncherConfig(launcherSettingsPatch(config))
  }

  function patchLauncherConfig(patch: LauncherConfigPatch): void {
    if (launcherConfig.value === null) return
    launcherConfig.value = { ...launcherConfig.value, ...patch }
  }

  function applyProjectSwitch(projectName: string, config: ProjectConfig | null): void {
    if (launcherConfig.value !== null) {
      launcherConfig.value = { ...launcherConfig.value, currentProject: projectName }
    }
    if (config !== null) setProjectConfig(config)
  }

  function addProject(projectName: string, config: ProjectConfig): void {
    const current = launcherConfig.value
    if (current !== null) {
      const names = current.projectNames.includes(projectName)
        ? current.projectNames
        : [...current.projectNames, projectName]
      launcherConfig.value = { ...current, projectNames: [...names], currentProject: projectName }
    }
    setProjectConfig(config)
  }

  function setProjectConfig(config: ProjectConfig): void {
    projectConfigs.value = { ...projectConfigs.value, [config.projectName]: config }
  }

  function dropProjectConfig(projectName: string): void {
    if (!(projectName in projectConfigs.value)) return
    const rest = { ...projectConfigs.value }
    delete rest[projectName]
    projectConfigs.value = rest
  }

  function hasProjectConfig(projectName: string): boolean {
    return projectName in projectConfigs.value
  }

  function setPendingCpmProjectPath(path: string | null): void {
    pendingCpmProjectPath.value = path
  }

  return {
    isLoading,
    launcherName,
    defaultParentPath,
    launcherConfig,
    version,
    offlineBuild,
    envProjectName,
    currentProject,
    projects,
    totalMemoryMb,
    projectConfig,
    pendingCpmProjectPath,
    hasProjects,
    needsOfflineSetup,
    hasLauncherConfig,
    isServerBuild,
    isOfflineProject,
    isOnlineProject,
    setLauncherConfig,
    applySavedLauncherConfig,
    patchLauncherConfig,
    applyProjectSwitch,
    addProject,
    setProjectConfig,
    dropProjectConfig,
    hasProjectConfig,
    setPendingCpmProjectPath,
  }
})
