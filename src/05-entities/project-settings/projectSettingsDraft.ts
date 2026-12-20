import type { ProjectConfig } from '@/06-shared'

export type ProjectDirtyField =
  | 'loaderVersion'
  | 'javaPath'
  | 'jvmArgs'
  | 'memoryRange'
  | 'cpuCores'
  | 'autoJoinServer'
  | 'optionalMods'

export interface ProjectSettingsDraft {
  loaderVersion: string
  javaPath: string
  javaVersion: number | null
  jvmArgs: string
  memoryRange: [number, number]
  cpuCores: number | null
  autoJoinServer: boolean
  optionalMods: string[]
}

export type ProjectDirtySnapshot = Pick<ProjectSettingsDraft, ProjectDirtyField>

export const MIN_MEMORY_MB = 512
const DEFAULT_MAX_MEMORY_MB = 4096

const parseMemory = (val: string | null | undefined, fallback: number): number => {
  if (!val) return fallback
  const num = parseInt(val.replace(/[^0-9]/g, ''), 10)
  if (Number.isNaN(num)) return fallback
  const mb = val.toUpperCase().includes('G') ? num * 1024 : num
  return Number.isFinite(mb) ? mb : fallback
}

export const emptyProjectSettingsDraft = (): ProjectSettingsDraft => ({
  loaderVersion: '',
  javaPath: '',
  javaVersion: null,
  jvmArgs: '',
  memoryRange: [MIN_MEMORY_MB, DEFAULT_MAX_MEMORY_MB],
  cpuCores: null,
  autoJoinServer: false,
  optionalMods: [],
})

export function projectSettingsDraftFromConfig(config: ProjectConfig): ProjectSettingsDraft {
  return {
    loaderVersion: config.loaderVersion ?? '',
    javaPath: config.javaPath ?? '',
    javaVersion: config.javaVersion ?? null,
    jvmArgs: (config.jvmArgs ?? []).join(', '),
    memoryRange: [
      parseMemory(config.minMemory, MIN_MEMORY_MB),
      parseMemory(config.maxMemory, DEFAULT_MAX_MEMORY_MB),
    ],
    cpuCores: config.cpuCores ?? null,
    autoJoinServer: config.autoJoinServer,
    optionalMods: config.optionalMods ?? [],
  }
}

export function pickProjectDirtyFields(draft: ProjectSettingsDraft): ProjectDirtySnapshot {
  return {
    loaderVersion: draft.loaderVersion,
    javaPath: draft.javaPath,
    jvmArgs: draft.jvmArgs,
    memoryRange: draft.memoryRange,
    cpuCores: draft.cpuCores,
    autoJoinServer: draft.autoJoinServer,
    optionalMods: draft.optionalMods,
  }
}
