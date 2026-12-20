import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore } from '../coreStore'
import type { LauncherConfig, ProjectConfig } from '@/06-shared'
import { makeLauncherConfig, makeProjectConfig as projectConfigFixture } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

const CORE_CONFIG: Partial<LauncherConfig> = {
  launcherPath: '/launcher',
  keepOldConfigs: false,
  autoUpdate: true,
  systemNotifications: false,
  minimizeToTray: false,
}

const makeProjectConfig = (overrides: Partial<ProjectConfig> = {}): ProjectConfig =>
  projectConfigFixture({
    projectName: 'Alpha',
    mcVersion: '1.21.1',
    minMemory: '512M',
    maxMemory: '2048M',
    ...overrides,
  })

type CoreStore = ReturnType<typeof useCoreStore>

const expectInvariant = (store: CoreStore): void => {
  const config = store.launcherConfig
  if (config === null) {
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
    return
  }
  expect(store.projects).toEqual(config.projectNames)
  if (store.projects.length === 0) {
    expect(store.currentProject).toBe('')
    return
  }
  expect(store.projects).toContain(store.currentProject)
}

describe('useCoreStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('starts with the loading state', () => {
    const store = useCoreStore()
    expect(store.isLoading).toBe(true)
    expect(store.hasLauncherConfig).toBe(false)
    expect(store.launcherConfig).toBeNull()
    expect(store.projectConfig).toBeNull()
    expect(store.offlineBuild).toBe(false)
  })

  it('setLauncherConfig stores the config and marks it present', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    expect(store.hasLauncherConfig).toBe(true)
    expect(store.launcherConfig?.theme).toBe('default-dark')
    expectInvariant(store)
  })

  it('setLauncherConfig prefers the saved project and mirrors the list', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha', 'Beta'], currentProject: 'Beta' }))
    expect(store.projects).toEqual(['Alpha', 'Beta'])
    expect(store.currentProject).toBe('Beta')
  })

  it('setLauncherConfig falls back to the first project when the saved one is missing', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha', 'Beta'], currentProject: 'Removed' }))
    expect(store.currentProject).toBe('Alpha')
  })

  it('setLauncherConfig falls back to the first project when nothing is saved', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: null }))
    expect(store.currentProject).toBe('Alpha')
  })

  it('setLauncherConfig keeps the current project empty without projects', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: [], currentProject: null }))
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
  })

  it('setLauncherConfig clears the stale current project when the list becomes empty', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: [], currentProject: null }))
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
  })

  it('setLauncherConfig(null) drops the config and resets the projection', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    store.setLauncherConfig(null)
    expect(store.hasLauncherConfig).toBe(false)
    expect(store.launcherConfig).toBeNull()
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
    expectInvariant(store)
  })

  it('copies the project list instead of sharing the config array', () => {
    const store = useCoreStore()
    const config = makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: null })
    store.setLauncherConfig(config)
    config.projectNames.push('Injected')
    expect(store.projects).toEqual(['Alpha'])
  })

  it('applySavedLauncherConfig keeps the live project scope and takes the saved fields', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha', 'Beta'], currentProject: 'Beta' }))

    store.applySavedLauncherConfig({ ...makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }), theme: 'lime-dark' })

    expect(store.launcherConfig?.theme).toBe('lime-dark')
    expect(store.launcherConfig?.projectNames).toEqual(['Alpha', 'Beta'])
    expect(store.launcherConfig?.currentProject).toBe('Beta')
    expect(store.projects).toEqual(['Alpha', 'Beta'])
    expect(store.currentProject).toBe('Beta')
    expectInvariant(store)
  })

  it('applySavedLauncherConfig keeps a freshly added project that the response predates', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    store.addProject('Beta', makeProjectConfig({ projectName: 'Beta' }))

    store.applySavedLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))

    expect(store.projects).toEqual(['Alpha', 'Beta'])
    expect(store.currentProject).toBe('Beta')
    expectInvariant(store)
  })

  it('applySavedLauncherConfig establishes the scope when no config exists yet', () => {
    const store = useCoreStore()

    store.applySavedLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))

    expect(store.launcherConfig?.projectNames).toEqual(['Alpha'])
    expect(store.projects).toEqual(['Alpha'])
    expect(store.currentProject).toBe('Alpha')
    expectInvariant(store)
  })

  it('applySavedLauncherConfig does not resurrect projects after the list became empty', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: [], currentProject: null }))

    store.applySavedLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))

    expect(store.launcherConfig?.projectNames).toEqual([])
    expect(store.launcherConfig?.currentProject).toBeNull()
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
    expectInvariant(store)
  })

  it('patchLauncherConfig replaces only the given fields and keeps the project scope', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha', 'Beta'], currentProject: 'Beta' }))

    store.patchLauncherConfig({ theme: 'lime-dark', debugMode: true })

    expect(store.launcherConfig?.theme).toBe('lime-dark')
    expect(store.launcherConfig?.debugMode).toBe(true)
    expect(store.launcherConfig?.launcherPath).toBe('/launcher')
    expect(store.launcherConfig?.projectNames).toEqual(['Alpha', 'Beta'])
    expect(store.launcherConfig?.currentProject).toBe('Beta')
    expect(store.projects).toEqual(['Alpha', 'Beta'])
    expect(store.currentProject).toBe('Beta')
    expectInvariant(store)
  })

  it('patchLauncherConfig ignores the patch when no config is loaded', () => {
    const store = useCoreStore()

    store.patchLauncherConfig({ theme: 'lime-dark' })

    expect(store.launcherConfig).toBeNull()
    expectInvariant(store)
  })

  it('patchLauncherConfig keeps a value written by another save between patches', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))

    store.patchLauncherConfig({ theme: 'lime-dark' })
    store.patchLauncherConfig({ debugMode: true })

    expect(store.launcherConfig?.theme).toBe('lime-dark')
    expect(store.launcherConfig?.debugMode).toBe(true)
    expectInvariant(store)
  })

  it('applyProjectSwitch updates the current project, its config and the launcher config', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha', 'Beta'], currentProject: 'Alpha' }))
    const beta = makeProjectConfig({ projectName: 'Beta' })
    store.applyProjectSwitch('Beta', beta)
    expect(store.currentProject).toBe('Beta')
    expect(store.projectConfig).toStrictEqual(beta)
    expect(store.launcherConfig?.currentProject).toBe('Beta')
    expectInvariant(store)
  })

  it('applyProjectSwitch without a launcher config keeps the scope empty and caches the config under its name', () => {
    const store = useCoreStore()
    const beta = makeProjectConfig({ projectName: 'Beta' })
    store.applyProjectSwitch('Beta', beta)
    expect(store.launcherConfig).toBeNull()
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
    expect(store.projectConfig).toBeNull()
    expect(store.hasProjectConfig('Beta')).toBe(true)
  })

  it('addProject appends the project, mirrors it into the launcher config and switches to it', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    const beta = makeProjectConfig({ projectName: 'Beta' })
    store.addProject('Beta', beta)
    expect(store.projects).toEqual(['Alpha', 'Beta'])
    expect(store.currentProject).toBe('Beta')
    expect(store.projectConfig).toStrictEqual(beta)
    expect(store.launcherConfig?.projectNames).toEqual(['Alpha', 'Beta'])
    expect(store.launcherConfig?.currentProject).toBe('Beta')
    expectInvariant(store)
  })

  it('addProject does not duplicate an existing project', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    store.addProject('Alpha', makeProjectConfig({ projectName: 'Alpha' }))
    expect(store.projects).toEqual(['Alpha'])
    expect(store.launcherConfig?.projectNames).toEqual(['Alpha'])
    expectInvariant(store)
  })

  it('addProject without a launcher config caches the config and keeps the scope empty', () => {
    const store = useCoreStore()
    const alpha = makeProjectConfig({ projectName: 'Alpha' })
    store.addProject('Alpha', alpha)
    expect(store.launcherConfig).toBeNull()
    expect(store.projects).toEqual([])
    expect(store.currentProject).toBe('')
    expect(store.projectConfig).toBeNull()
    expect(store.hasProjectConfig('Alpha')).toBe(true)
  })

  it('setProjectConfig replaces the current project config and dropProjectConfig clears it', () => {
    const store = useCoreStore()
    setProjectScope(store, 'Alpha')
    store.setProjectConfig(makeProjectConfig({ online: true }))
    expect(store.isOnlineProject).toBe(true)
    store.setProjectConfig(makeProjectConfig({ online: false }))
    expect(store.isOfflineProject).toBe(true)
    store.dropProjectConfig('Alpha')
    expect(store.projectConfig).toBeNull()
    expect(store.isOfflineProject).toBe(false)
    expect(store.isOnlineProject).toBe(false)
  })

  it('setPendingCpmProjectPath sets and clears the pending path', () => {
    const store = useCoreStore()
    expect(store.pendingCpmProjectPath).toBeNull()
    store.setPendingCpmProjectPath('/models/custom.cpmproject')
    expect(store.pendingCpmProjectPath).toBe('/models/custom.cpmproject')
    store.setPendingCpmProjectPath(null)
    expect(store.pendingCpmProjectPath).toBeNull()
  })

  it('isOfflineProject and isOnlineProject reflect only the project config', () => {
    const store = useCoreStore()
    setProjectScope(store, 'Alpha')
    expect(store.isOfflineProject).toBe(false)
    expect(store.isOnlineProject).toBe(false)

    store.setProjectConfig(makeProjectConfig({ online: true }))
    expect(store.isOnlineProject).toBe(true)
    expect(store.isOfflineProject).toBe(false)

    store.setProjectConfig(makeProjectConfig({ online: false }))
    expect(store.isOnlineProject).toBe(false)
    expect(store.isOfflineProject).toBe(true)

    store.dropProjectConfig('Alpha')
    expect(store.isOnlineProject).toBe(false)
    expect(store.isOfflineProject).toBe(false)
  })

  it('isServerBuild mirrors the offline build flag regardless of the project config', () => {
    const store = useCoreStore()
    expect(store.isServerBuild).toBe(true)

    store.offlineBuild = true
    expect(store.isServerBuild).toBe(false)

    store.setProjectConfig(makeProjectConfig({ online: true }))
    expect(store.isServerBuild).toBe(false)

    store.offlineBuild = false
    expect(store.isServerBuild).toBe(true)
  })

  it('hasProjects follows the project list across store updates', () => {
    const store = useCoreStore()
    expect(store.hasProjects).toBe(false)

    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    expect(store.hasProjects).toBe(true)

    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: [], currentProject: null }))
    expect(store.hasProjects).toBe(false)

    store.addProject('Beta', makeProjectConfig({ projectName: 'Beta' }))
    expect(store.hasProjects).toBe(true)

    store.setLauncherConfig(null)
    expect(store.hasProjects).toBe(false)
  })

  it('needsOfflineSetup is true only for an offline build without projects', () => {
    const store = useCoreStore()
    expect(store.needsOfflineSetup).toBe(false)

    store.offlineBuild = true
    expect(store.needsOfflineSetup).toBe(true)

    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    expect(store.needsOfflineSetup).toBe(false)
  })

  it('keeps the projection in sync across mixed store updates', () => {
    const store = useCoreStore()
    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha', 'Beta'], currentProject: 'Beta' }))
    expectInvariant(store)

    store.applyProjectSwitch('Alpha', makeProjectConfig({ projectName: 'Alpha' }))
    expectInvariant(store)

    store.addProject('Gamma', makeProjectConfig({ projectName: 'Gamma' }))
    expectInvariant(store)

    store.setLauncherConfig(makeLauncherConfig({ ...CORE_CONFIG, projectNames: ['Alpha'], currentProject: 'Alpha' }))
    expectInvariant(store)

    store.setLauncherConfig(null)
    expectInvariant(store)
  })

  it('keys the project config by project name and exposes only the current project config', () => {
    const store = useCoreStore()
    setProjectScope(store, 'Alpha', ['Alpha', 'Beta'])
    const alpha = makeProjectConfig({ projectName: 'Alpha', online: true })
    const beta = makeProjectConfig({ projectName: 'Beta', online: false })

    store.setProjectConfig(alpha)
    expect(store.projectConfig).toStrictEqual(alpha)
    expect(store.isOnlineProject).toBe(true)

    setProjectScope(store, 'Beta', ['Alpha', 'Beta'])
    expect(store.projectConfig).toBeNull()
    expect(store.isOnlineProject).toBe(false)

    store.setProjectConfig(beta)
    expect(store.projectConfig).toStrictEqual(beta)
    expect(store.isOfflineProject).toBe(true)

    setProjectScope(store, 'Alpha', ['Alpha', 'Beta'])
    expect(store.projectConfig).toStrictEqual(alpha)
    expect(store.isOnlineProject).toBe(true)
  })

  it('stores a late project config under its own project without touching the current one', () => {
    const store = useCoreStore()
    setProjectScope(store, 'Beta', ['Alpha', 'Beta'])
    const beta = makeProjectConfig({ projectName: 'Beta', online: false })
    store.setProjectConfig(beta)

    const alpha = makeProjectConfig({ projectName: 'Alpha', online: true })
    store.setProjectConfig(alpha)

    expect(store.projectConfig).toStrictEqual(beta)
    expect(store.hasProjectConfig('Alpha')).toBe(true)

    setProjectScope(store, 'Alpha', ['Alpha', 'Beta'])
    expect(store.projectConfig).toStrictEqual(alpha)
    expect(store.hasProjectConfig('Beta')).toBe(true)
  })

  it('dropProjectConfig removes only the requested project', () => {
    const store = useCoreStore()
    setProjectScope(store, 'Alpha', ['Alpha', 'Beta'])
    const alpha = makeProjectConfig({ projectName: 'Alpha' })
    const beta = makeProjectConfig({ projectName: 'Beta' })
    store.setProjectConfig(alpha)
    store.setProjectConfig(beta)

    store.dropProjectConfig('Alpha')

    expect(store.hasProjectConfig('Alpha')).toBe(false)
    expect(store.projectConfig).toBeNull()
    expect(store.hasProjectConfig('Beta')).toBe(true)

    setProjectScope(store, 'Beta', ['Alpha', 'Beta'])
    expect(store.projectConfig).toStrictEqual(beta)
  })

  it('reports a missing project config as null without a current project', () => {
    const store = useCoreStore()
    store.setProjectConfig(makeProjectConfig({ projectName: 'Alpha' }))

    expect(store.currentProject).toBe('')
    expect(store.projectConfig).toBeNull()
    expect(store.hasProjectConfig('Alpha')).toBe(true)
  })
})
