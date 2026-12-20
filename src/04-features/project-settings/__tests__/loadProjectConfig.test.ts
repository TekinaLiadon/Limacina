import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useProjectSettingsStore } from '@/05-entities'
import { loadSettingsProject } from '@/06-shared/api'
import type { ProjectConfig } from '@/06-shared'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'
import { loadProjectConfig } from '../loadProjectConfig'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  loadSettingsProject: vi.fn(),
}))

describe('loadProjectConfig', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(loadSettingsProject).mockReset()
  })

  it('loads the config into the single source for the requested project', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'Alpha', ['Alpha', 'Beta'])
    const loaded = makeProjectConfig({ projectName: 'Alpha', online: true })
    vi.mocked(loadSettingsProject).mockResolvedValue(loaded)

    const ok = await loadProjectConfig('Alpha')

    expect(ok).toBe(true)
    expect(core.projectConfig).toStrictEqual(loaded)
    expect(useProjectSettingsStore().isLoading).toBe(false)
  })

  it('skips the backend call when the project config is already loaded', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'Alpha')
    core.setProjectConfig(makeProjectConfig({ projectName: 'Alpha' }))

    const ok = await loadProjectConfig('Alpha')

    expect(ok).toBe(true)
    expect(loadSettingsProject).not.toHaveBeenCalled()
  })

  it('drops the project config and records the load error for the project', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'Alpha')
    core.setProjectConfig(makeProjectConfig({ projectName: 'Alpha' }))
    vi.mocked(loadSettingsProject).mockRejectedValue(new Error('config locked'))

    const ok = await loadProjectConfig('Alpha', true)

    expect(ok).toBe(false)
    expect(core.hasProjectConfig('Alpha')).toBe(false)
    expect(core.projectConfig).toBeNull()
    expect(useProjectSettingsStore().loadError).toBe('config locked')
  })

  it('stores a late response under its own project without touching the current project', async () => {
    const core = useCoreStore()
    setProjectScope(core, 'Beta', ['Alpha', 'Beta'])
    const beta = makeProjectConfig({ projectName: 'Beta', online: false })
    core.setProjectConfig(beta)
    let release: (config: ProjectConfig) => void = () => {}
    vi.mocked(loadSettingsProject).mockImplementationOnce(
      () =>
        new Promise<ProjectConfig>((resolve) => {
          release = resolve
        }),
    )

    const pending = loadProjectConfig('Alpha')
    const alpha = makeProjectConfig({ projectName: 'Alpha', online: true })
    release(alpha)
    await pending

    expect(core.currentProject).toBe('Beta')
    expect(core.projectConfig).toStrictEqual(beta)
    expect(core.hasProjectConfig('Alpha')).toBe(true)
    expect(core.hasProjectConfig('Beta')).toBe(true)
  })
})
