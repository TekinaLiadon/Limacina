import type { useCoreStore } from '@/05-entities'
import type { LauncherConfig, ProjectConfig } from '@/06-shared'
import { makeLauncherConfig } from './fixtures'

type CoreStore = ReturnType<typeof useCoreStore>

const mergeLauncherConfig = (core: CoreStore, overrides: Partial<LauncherConfig>): void => {
  const base = core.launcherConfig ?? makeLauncherConfig()
  core.setLauncherConfig({ ...base, ...overrides })
}

export const setProjectScope = (
  core: CoreStore,
  currentProject: string,
  projectNames: string[] = currentProject === '' ? [] : [currentProject],
): void => {
  const current = currentProject === '' ? null : currentProject
  if (core.launcherConfig === null && current === null) return
  mergeLauncherConfig(core, { projectNames: [...projectNames], currentProject: current })
}

export const setProjectNames = (core: CoreStore, projectNames: string[]): void => {
  const current = core.currentProject
  const nextCurrent = projectNames.includes(current) ? current : projectNames[0] ?? null
  mergeLauncherConfig(core, { projectNames: [...projectNames], currentProject: nextCurrent })
}

export const seedProjectConfig = (core: CoreStore, config: ProjectConfig): void => {
  const names = core.projects.includes(config.projectName) ? core.projects : [config.projectName]
  setProjectScope(core, config.projectName, names)
  core.setProjectConfig(config)
}
