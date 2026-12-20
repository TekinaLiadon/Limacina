import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useProjectSettingsStore } from '@/05-entities'
import type { ProjectConfig } from '@/06-shared'
import { makeProjectConfig as projectConfigFixture } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'
import {
  emptyProjectSettingsDraft,
  projectSettingsDraftFromConfig,
} from '../projectSettingsDraft'

const seed = (overrides: Partial<ProjectConfig> = {}): void => {
  const core = useCoreStore()
  setProjectScope(core, 'Alpha')
  core.setProjectConfig(projectConfigFixture({ projectName: 'Alpha', ...overrides }))
}

describe('useProjectSettingsStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('starts with an empty draft and not dirty', () => {
    const store = useProjectSettingsStore()

    expect(store.config).toEqual(emptyProjectSettingsDraft())
    expect(store.isLoaded).toBe(false)
    expect(store.isDirty).toBe(false)
    expect(store.isFieldDirty('javaPath')).toBe(false)
  })

  it('seeds the draft from the project config and clears the dirty state', () => {
    const store = useProjectSettingsStore()
    seed({
      javaPath: '/java',
      jvmArgs: ['-Xms512M', '-XX:+UseG1GC'],
      minMemory: '-Xms512M',
      maxMemory: '-Xmx4G',
    })

    expect(store.isLoaded).toBe(true)
    expect(store.config.javaPath).toBe('/java')
    expect(store.config.jvmArgs).toBe('-Xms512M, -XX:+UseG1GC')
    expect(store.config.memoryRange).toEqual([512, 4096])
    expect(store.isDirty).toBe(false)
  })

  it('tracks the dirty fields of the draft', () => {
    seed()
    const store = useProjectSettingsStore()

    expect(store.isDirty).toBe(false)
    store.config.javaPath = '/edited'
    expect(store.isDirty).toBe(true)
    expect(store.isFieldDirty('javaPath')).toBe(true)
    expect(store.isFieldDirty('jvmArgs')).toBe(false)

    store.config.javaPath = ''
    expect(store.isDirty).toBe(false)
  })

  it('does not mark the form dirty for fields outside the tracked set', () => {
    seed()
    const store = useProjectSettingsStore()

    store.config.javaVersion = 21

    expect(store.config.javaVersion).toBe(21)
    expect(store.isDirty).toBe(false)
  })

  it('reseeds the draft when the project config is replaced', () => {
    seed({ javaPath: '/java' })
    const core = useCoreStore()
    const store = useProjectSettingsStore()
    store.config.javaPath = '/edited'
    expect(store.isDirty).toBe(true)

    core.setProjectConfig(projectConfigFixture({ projectName: 'Alpha', javaPath: '/fresh' }))

    expect(store.config.javaPath).toBe('/fresh')
    expect(store.isDirty).toBe(false)
  })

  it('resets the draft when the project config is dropped', () => {
    seed({ javaPath: '/java' })
    const core = useCoreStore()
    const store = useProjectSettingsStore()
    store.config.javaPath = '/edited'

    core.dropProjectConfig('Alpha')

    expect(store.isLoaded).toBe(false)
    expect(store.config).toEqual(emptyProjectSettingsDraft())
    expect(store.isDirty).toBe(false)
  })

  it('keeps the loading, error and saving status per project', () => {
    const core = useCoreStore()
    setProjectScope(core, 'Alpha', ['Alpha', 'Beta'])
    const store = useProjectSettingsStore()

    store.startLoading('Alpha')
    expect(store.isLoading).toBe(true)
    expect(store.isLoadingProject('Alpha')).toBe(true)
    expect(store.isLoadingProject('Beta')).toBe(false)

    store.applyError('Alpha', 'locked')
    store.finishLoading('Alpha')
    expect(store.isLoading).toBe(false)
    expect(store.loadError).toBe('locked')

    setProjectScope(core, 'Beta', ['Alpha', 'Beta'])
    expect(store.loadError).toBe('')
    expect(store.isLoading).toBe(false)

    store.startSaving('Beta')
    expect(store.isSaving).toBe(true)
    store.finishSaving('Beta')
    expect(store.isSaving).toBe(false)
  })

  it('clears the previous error when a project starts loading again', () => {
    const core = useCoreStore()
    setProjectScope(core, 'Alpha')
    const store = useProjectSettingsStore()
    store.applyError('Alpha', 'locked')

    store.startLoading('Alpha')

    expect(store.loadError).toBe('')
    expect(store.isLoading).toBe(true)
  })
})

describe('projectSettingsDraftFromConfig', () => {
  const makeConfig = (overrides: Partial<ProjectConfig> = {}): ProjectConfig =>
    projectConfigFixture({
      projectName: 'Alpha',
      modLoader: 'fabric',
      minMemory: '-Xms512M',
      maxMemory: '-Xmx4G',
      ...overrides,
    })

  it('maps the config fields into the draft defaults', () => {
    const draft = projectSettingsDraftFromConfig(makeConfig())
    expect(draft.loaderVersion).toBe('')
    expect(draft.javaPath).toBe('')
    expect(draft.javaVersion).toBeNull()
    expect(draft.jvmArgs).toBe('')
    expect(draft.memoryRange).toEqual([512, 4096])
  })

  it('maps memory and jvm args into editable strings', () => {
    const draft = projectSettingsDraftFromConfig(
      makeConfig({
        loaderVersion: '0.15.0',
        javaPath: '/java',
        javaVersion: 21,
        jvmArgs: ['-Xms512M', '-XX:+UseG1GC'],
        minMemory: '2G',
        maxMemory: '-Xmx8192M',
      }),
    )
    expect(draft.loaderVersion).toBe('0.15.0')
    expect(draft.javaPath).toBe('/java')
    expect(draft.javaVersion).toBe(21)
    expect(draft.jvmArgs).toBe('-Xms512M, -XX:+UseG1GC')
    expect(draft.memoryRange).toEqual([2048, 8192])
  })

  it('falls back to default memory values for unreadable entries', () => {
    const draft = projectSettingsDraftFromConfig(makeConfig({ minMemory: 'abc', maxMemory: '' }))
    expect(draft.memoryRange).toEqual([512, 4096])
  })

  it('maps cpu cores with auto as the fallback', () => {
    expect(projectSettingsDraftFromConfig(makeConfig()).cpuCores).toBeNull()
    expect(projectSettingsDraftFromConfig(makeConfig({ cpuCores: null })).cpuCores).toBeNull()
    expect(projectSettingsDraftFromConfig(makeConfig({ cpuCores: 4 })).cpuCores).toBe(4)
  })

  it('maps the optional mods selection into the draft', () => {
    const draft = projectSettingsDraftFromConfig(
      makeConfig({ optionalMods: ['optional-mods/opt.jar', 'optional-mods/other.jar'] }),
    )
    expect(draft.optionalMods).toEqual(['optional-mods/opt.jar', 'optional-mods/other.jar'])
  })

  it('maps a config without an optional mods field to an empty selection', () => {
    const config = makeConfig()
    delete (config as Partial<ProjectConfig>).optionalMods

    expect(projectSettingsDraftFromConfig(config).optionalMods).toEqual([])
  })
})
