import { describe, expect, it } from 'vitest'
import router from '../router'

interface OldAddress {
  path: string
  name: string
}

const OLD_ADDRESSES: OldAddress[] = [
  { path: '/', name: 'Accounts' },
  { path: '/add-profile', name: 'AddProfile' },
  { path: '/settings/launcher', name: 'SettingsLauncher' },
  { path: '/settings/project', name: 'SettingsProject' },
  { path: '/settings/game', name: 'SettingsGame' },
  { path: '/settings/skin', name: 'SettingsSkin' },
  { path: '/settings/account', name: 'SettingsAccount' },
  { path: '/settings/model', name: 'SettingsModel' },
  { path: '/mods', name: 'Mods' },
  { path: '/debug', name: 'Debug' },
  { path: '/setup', name: 'Setup' },
]

const NAVIGATION_NAMES: string[] = [
  'Accounts',
  'Mods',
  'Debug',
  'SettingsLauncher',
  'SettingsProject',
  'SettingsGame',
  'SettingsSkin',
  'SettingsAccount',
  'SettingsModel',
]

describe('real router (TC-36, TC-37)', () => {
  it.each(OLD_ADDRESSES)('opens $path directly as $name without a redirect', async ({ path, name }) => {
    await router.push(path)

    expect(router.currentRoute.value.name).toBe(name)
    expect(router.currentRoute.value.redirectedFrom).toBeUndefined()
  })

  it('TC-36: keeps the AddProfile route registered and reachable', async () => {
    const addProfile = router.getRoutes().find((route) => route.name === 'AddProfile')

    expect(addProfile?.path).toBe('/add-profile')
    await router.push('/add-profile')
    expect(router.currentRoute.value.name).toBe('AddProfile')
  })

  it('TC-37: declares every navigation route by its old name', () => {
    const routeNames = router.getRoutes().map((route) => route.name).filter((name) => typeof name === 'string')

    for (const name of NAVIGATION_NAMES) expect(routeNames).toContain(name)
  })

  it('TC-37: opens the settings root on the launcher page', async () => {
    await router.push('/settings')

    expect(router.currentRoute.value.name).toBe('SettingsLauncher')
  })

  it('TC-37: keeps the catch-all redirect to Accounts for unknown addresses', async () => {
    await router.push('/no-such-page')

    expect(router.currentRoute.value.name).toBe('Accounts')
  })
})
