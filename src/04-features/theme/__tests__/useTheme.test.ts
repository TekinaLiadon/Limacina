import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useNotificationStore, useSettingsStore, type ThemeMode } from '@/05-entities'
import type { LauncherConfig } from '@/06-shared'
import { withSetup } from '@/test-support/withSetup'

const THEME_KEY = 'limacina-theme'

const api = vi.hoisted(() => ({
  saveTheme: vi.fn(),
  setWindowBackgroundColor: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  saveTheme: api.saveTheme,
  setWindowBackgroundColor: api.setWindowBackgroundColor,
}))

interface ThemeApi {
  isSwitching: { value: boolean }
  switchDirection: { value: 'to-light' | 'to-dark' }
}

describe('useTheme', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.resetModules()
    localStorage.clear()
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    api.saveTheme.mockReset()
    api.saveTheme.mockResolvedValue({} as never)
    api.setWindowBackgroundColor.mockReset()
    api.setWindowBackgroundColor.mockResolvedValue(undefined)
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.restoreAllMocks()
  })

  const loadTheme = async (): Promise<ThemeApi> => {
    const { useTheme } = await import('../useTheme')
    const { result } = withSetup(() => useTheme())
    return {
      isSwitching: result.isSwitching,
      switchDirection: result.switchDirection,
    }
  }

  const prepareStore = (family: string, mode: ThemeMode, animations: boolean): void => {
    const settings = useSettingsStore()
    settings.setTheme(family, mode)
    settings.setAnimationsEnabled(animations)
  }

  const appliedTheme = (): string | null => document.documentElement.getAttribute('data-theme')

  it('applies the current theme on setup', async () => {
    prepareStore('lime', 'dark', true)

    await loadTheme()

    expect(appliedTheme()).toBe('default-dark')
    expect(useSettingsStore().theme).toBe('lime-dark')
    expect(localStorage.getItem(THEME_KEY)).toBe('lime-dark')
  })

  it('switches within the same mode immediately', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'dark')
    await nextTick()

    expect(appliedTheme()).toBe('default-dark')
    expect(theme.isSwitching.value).toBe(false)
    expect(api.saveTheme).toHaveBeenCalledWith('lime-dark')
    expect(useSettingsStore().theme).toBe('lime-dark')
    expect(localStorage.getItem(THEME_KEY)).toBe('lime-dark')
  })

  it('plays the switch animation across modes when animations are on', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()

    expect(theme.isSwitching.value).toBe(true)
    expect(theme.switchDirection.value).toBe('to-light')
    expect(appliedTheme()).toBe('default-dark')

    await vi.advanceTimersByTimeAsync(1500)

    expect(appliedTheme()).toBe('default-light')
    expect(theme.isSwitching.value).toBe(false)
  })

  it('keeps the applied theme when a stale switch timer fires', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()
    expect(theme.isSwitching.value).toBe(true)

    useSettingsStore().setTheme('default', 'light')
    await nextTick()

    expect(appliedTheme()).toBe('default-light')
    expect(theme.isSwitching.value).toBe(false)

    await vi.advanceTimersByTimeAsync(1500)

    expect(appliedTheme()).toBe('default-light')
  })

  it('cancels the pending switch timer when the next change skips animation', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()
    expect(theme.isSwitching.value).toBe(true)

    useSettingsStore().setAnimationsEnabled(false)
    useSettingsStore().setTheme('default', 'light')
    await nextTick()

    expect(appliedTheme()).toBe('default-light')
    expect(theme.isSwitching.value).toBe(false)

    await vi.advanceTimersByTimeAsync(1500)

    expect(appliedTheme()).toBe('default-light')
  })

  it('reports the direction for a light to dark switch', async () => {
    prepareStore('lime', 'light', true)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'dark')
    await nextTick()

    expect(theme.isSwitching.value).toBe(true)
    expect(theme.switchDirection.value).toBe('to-dark')

    await vi.advanceTimersByTimeAsync(1500)
    expect(appliedTheme()).toBe('default-dark')
  })

  it('applies the cross-mode change immediately when animations are off', async () => {
    prepareStore('default', 'dark', false)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()

    expect(appliedTheme()).toBe('default-light')
    expect(theme.isSwitching.value).toBe(false)
  })

  it('reads the switch duration at the moment of the switch', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    vi.spyOn(window, 'getComputedStyle').mockImplementation(
      (() => ({
        getPropertyValue: (prop: string): string =>
          prop === '--switch-duration' ? '0.1s' : '',
      })) as unknown as typeof window.getComputedStyle,
    )

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()
    expect(theme.isSwitching.value).toBe(true)

    await vi.advanceTimersByTimeAsync(100)

    expect(appliedTheme()).toBe('default-light')
    expect(theme.isSwitching.value).toBe(false)
  })

  it('toasts when the theme choice cannot be saved', async () => {
    prepareStore('default', 'dark', true)
    api.saveTheme.mockRejectedValue(new Error('disk full'))
    await loadTheme()

    useSettingsStore().setTheme('lime', 'dark')
    await nextTick()
    await Promise.resolve()

    expect(useNotificationStore().message).toBe(
      'Тема применена, но не сохранена: после перезапуска вернётся прежняя',
    )
  })

  it('patches only the saved theme and keeps the live project scope and newer fields', async () => {
    prepareStore('default', 'dark', true)
    const core = useCoreStore()
    core.setLauncherConfig({
      theme: 'default-dark',
      debugMode: false,
      projectNames: ['alpha', 'beta'],
      currentProject: 'beta',
    } as LauncherConfig)
    api.saveTheme.mockResolvedValue({
      theme: 'lime-dark',
      debugMode: false,
      projectNames: ['alpha'],
      currentProject: 'alpha',
    } as LauncherConfig)
    await loadTheme()

    core.patchLauncherConfig({ debugMode: true })
    useSettingsStore().setTheme('lime', 'dark')
    await nextTick()
    await Promise.resolve()
    await Promise.resolve()

    expect(core.launcherConfig?.theme).toBe('lime-dark')
    expect(core.launcherConfig?.debugMode).toBe(true)
    expect(core.projects).toEqual(['alpha', 'beta'])
    expect(core.currentProject).toBe('beta')
  })

  it('drops a stale theme response that lands after a newer switch', async () => {
    prepareStore('default', 'dark', true)
    const core = useCoreStore()
    core.setLauncherConfig({
      theme: 'default-dark',
      debugMode: false,
      projectNames: ['alpha'],
      currentProject: 'alpha',
    } as LauncherConfig)
    let releaseFirst: () => void = () => {}
    api.saveTheme
      .mockImplementationOnce(
        () =>
          new Promise<LauncherConfig>((resolve) => {
            releaseFirst = (): void => resolve({ theme: 'lime-dark' } as LauncherConfig)
          }),
      )
      .mockResolvedValueOnce({ theme: 'spark-dark' } as LauncherConfig)
    await loadTheme()

    useSettingsStore().setTheme('lime', 'dark')
    await nextTick()
    useSettingsStore().setTheme('spark', 'dark')
    await nextTick()
    await Promise.resolve()
    await Promise.resolve()

    expect(core.launcherConfig?.theme).toBe('spark-dark')

    releaseFirst()
    await Promise.resolve()
    await Promise.resolve()

    expect(core.launcherConfig?.theme).toBe('spark-dark')
  })

  it('applies the hydration theme immediately without animation or save', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    useSettingsStore().hydrateTheme('lime-light')
    await nextTick()

    expect(appliedTheme()).toBe('default-light')
    expect(theme.isSwitching.value).toBe(false)
    expect(api.saveTheme).not.toHaveBeenCalled()
    expect(useSettingsStore().theme).toBe('lime-light')
    expect(localStorage.getItem(THEME_KEY)).toBe('lime-light')
  })

  it('keeps the interactive switch after a hydration without divergence', async () => {
    prepareStore('default', 'dark', true)
    const theme = await loadTheme()

    useSettingsStore().hydrateTheme('default-dark')
    await nextTick()

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()

    expect(theme.isSwitching.value).toBe(true)
    expect(api.saveTheme).toHaveBeenCalledWith('lime-light')
  })

  it('clears the pending switch timer when the consumer scope disposes', async () => {
    prepareStore('default', 'dark', true)
    const { useTheme } = await import('../useTheme')
    const { result, unmount } = withSetup(() => useTheme())

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()
    expect(result.isSwitching.value).toBe(true)

    unmount()
    expect(result.isSwitching.value).toBe(false)

    await vi.advanceTimersByTimeAsync(1500)

    expect(appliedTheme()).toBe('default-dark')
    expect(result.isSwitching.value).toBe(false)
  })

  it('TC-14: renders the base theme for a saved family theme and keeps the saved choice', async () => {
    prepareStore('lime', 'dark', true)
    const core = useCoreStore()
    core.setLauncherConfig({ theme: 'lime-dark', debugMode: false, projectNames: ['alpha'], currentProject: 'alpha' } as LauncherConfig)

    await loadTheme()

    expect(appliedTheme()).toBe('default-dark')
    expect(useSettingsStore().theme).toBe('lime-dark')
    expect(localStorage.getItem(THEME_KEY)).toBe('lime-dark')
    expect(core.launcherConfig?.theme).toBe('lime-dark')
    expect(api.saveTheme).not.toHaveBeenCalled()
  })

  it('TC-14: renders the base light theme for a saved monologue-light', async () => {
    prepareStore('monologue', 'light', true)

    await loadTheme()

    expect(appliedTheme()).toBe('default-light')
    expect(useSettingsStore().theme).toBe('monologue-light')
    expect(localStorage.getItem(THEME_KEY)).toBe('monologue-light')
  })

  it('TC-19: switching the mode while a family theme is saved renders the base theme', async () => {
    prepareStore('lime', 'dark', true)
    const core = useCoreStore()
    core.setLauncherConfig({ theme: 'lime-dark', debugMode: false, projectNames: ['alpha'], currentProject: 'alpha' } as LauncherConfig)
    const theme = await loadTheme()

    useSettingsStore().setTheme('lime', 'light')
    await nextTick()
    await Promise.resolve()
    await Promise.resolve()

    expect(theme.isSwitching.value).toBe(true)
    expect(appliedTheme()).toBe('default-dark')

    await vi.advanceTimersByTimeAsync(1500)

    expect(appliedTheme()).toBe('default-light')
    expect(useSettingsStore().theme).toBe('lime-light')
    expect(localStorage.getItem(THEME_KEY)).toBe('lime-light')
    expect(core.launcherConfig?.theme).toBe('lime-light')
  })
})
