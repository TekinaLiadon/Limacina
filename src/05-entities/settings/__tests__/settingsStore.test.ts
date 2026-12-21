import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useServerStore } from '../../server/serverStore'
import { useSettingsStore } from '../settingsStore'
import { THEME_FAMILIES } from '../themes'

const THEME_KEY = 'limacina-theme'
const ANIMATIONS_KEY = 'limacina-animations'

describe('useSettingsStore', () => {
  beforeEach(() => {
    localStorage.clear()
    delete document.documentElement.dataset.animations
    setActivePinia(createPinia())
  })

  it('defaults to the standard dark theme and enabled animations', () => {
    const store = useSettingsStore()
    expect(store.theme).toBe('default-dark')
    expect(store.animationsEnabled).toBe(true)
    expect(store.isDark).toBe(true)
    expect(store.themeMode).toBe('dark')
    expect(store.themeFamily).toBe('default')
  })

  it('restores a cached theme on init', () => {
    localStorage.setItem(THEME_KEY, 'lime-light')
    const store = useSettingsStore()
    expect(store.theme).toBe('lime-light')
    expect(store.isDark).toBe(false)
    expect(store.themeFamily).toBe('lime')
    expect(store.themeMode).toBe('light')
  })

  it('falls back to the default theme for an unknown cached value', () => {
    localStorage.setItem(THEME_KEY, 'bogus-dark')
    const store = useSettingsStore()
    expect(store.theme).toBe('default-dark')
  })

  it('restores the cached animations preference on init', () => {
    localStorage.setItem(ANIMATIONS_KEY, 'off')
    const store = useSettingsStore()
    expect(store.animationsEnabled).toBe(false)
    expect(document.documentElement.dataset.animations).toBe('off')
  })

  it('keeps animations enabled when the cache is missing or mangled', () => {
    localStorage.setItem(ANIMATIONS_KEY, 'whatever')
    expect(useSettingsStore().animationsEnabled).toBe(true)
    localStorage.removeItem(ANIMATIONS_KEY)
    setActivePinia(createPinia())
    expect(useSettingsStore().animationsEnabled).toBe(true)
  })

  it('persists theme changes and applies them to the state', () => {
    const store = useSettingsStore()
    store.setTheme('spark', 'light')
    expect(store.theme).toBe('spark-light')
    expect(localStorage.getItem(THEME_KEY)).toBe('spark-light')
    expect(store.isDark).toBe(false)
  })

  it('normalizes unknown themes to the default on set', () => {
    const store = useSettingsStore()
    store.setTheme('nope', 'dark')
    expect(store.theme).toBe('default-dark')
    expect(localStorage.getItem(THEME_KEY)).toBe('default-dark')
  })

  it('sets the theme from the family and mode parts', () => {
    const store = useSettingsStore()
    store.setTheme('monologue', 'dark')
    expect(store.theme).toBe('monologue-dark')
    expect(store.themeFamily).toBe('monologue')
    expect(store.themeMode).toBe('dark')

    store.setTheme('monologue', 'light')
    expect(store.theme).toBe('monologue-light')
    expect(store.themeFamily).toBe('monologue')
    expect(store.themeMode).toBe('light')
  })

  it('keeps isDark in sync with the parsed theme mode for every theme', () => {
    const store = useSettingsStore()
    for (const family of THEME_FAMILIES) {
      for (const mode of ['dark', 'light'] as const) {
        store.setTheme(family.id, mode)
        expect(store.theme).toBe(`${family.id}-${mode}`)
        expect(store.themeMode).toBe(mode)
        expect(store.isDark).toBe(mode === 'dark')
      }
    }
  })

	  it('applies an explicit animations value', () => {
	    const store = useSettingsStore()
	    store.setAnimationsEnabled(false)
	    expect(store.animationsEnabled).toBe(false)
	    store.setAnimationsEnabled(true)
	    expect(document.documentElement.dataset.animations).toBe('on')
	  })

	  it('TC-4 setAnimationsEnabled updates the state, the dataset and localStorage', () => {
	    const store = useSettingsStore()
	    store.setAnimationsEnabled(false)
	    expect(store.animationsEnabled).toBe(false)
	    expect(document.documentElement.dataset.animations).toBe('off')
	    expect(localStorage.getItem(ANIMATIONS_KEY)).toBe('off')

	    store.setAnimationsEnabled(true)
	    expect(store.animationsEnabled).toBe(true)
	    expect(document.documentElement.dataset.animations).toBe('on')
	    expect(localStorage.getItem(ANIMATIONS_KEY)).toBe('on')
	  })

		  it('TC-4 settingsStore has no dead toggleAnimations action', () => {
		    const store = useSettingsStore() as unknown as Record<string, unknown>
		    expect(store.toggleAnimations).toBeUndefined()
		    expect(typeof store.setAnimationsEnabled).toBe('function')
		    const server = useServerStore() as unknown as Record<string, unknown>
		    expect(server.resetServerState).toBeUndefined()
		  })

  it('hydrates the config theme and marks the divergent one', () => {
    const store = useSettingsStore()
    store.hydrateTheme('lime-light')

    expect(store.theme).toBe('lime-light')
    expect(localStorage.getItem(THEME_KEY)).toBe('lime-light')
    expect(store.lastHydratedTheme).toBe('lime-light')

    store.clearHydratedTheme()
    expect(store.lastHydratedTheme).toBeNull()
  })

  it('skips the hydration marker when the config theme matches the current one', () => {
    const store = useSettingsStore()
    store.hydrateTheme('default-dark')

    expect(store.theme).toBe('default-dark')
    expect(store.lastHydratedTheme).toBeNull()
  })

  it('normalizes an unknown config theme on hydration', () => {
    const store = useSettingsStore()
    store.setTheme('lime', 'dark')

    store.hydrateTheme('nope-light')

    expect(store.theme).toBe('default-dark')
    expect(store.lastHydratedTheme).toBe('default-dark')
  })

  it('clears the hydration marker on an explicit theme change', () => {
    const store = useSettingsStore()
    store.hydrateTheme('lime-light')
    expect(store.lastHydratedTheme).toBe('lime-light')

    store.setTheme('monologue', 'dark')
    expect(store.lastHydratedTheme).toBeNull()
  })
})
