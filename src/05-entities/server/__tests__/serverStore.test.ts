import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useServerStore } from '@/05-entities'
import type { ServerStatus } from '@/06-shared'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

describe('useServerStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
  })

  it('starts with an unknown status and reachability', () => {
    const store = useServerStore()
    expect(store.serverStatus).toBeNull()
    expect(store.isServerReachable).toBeNull()
    expect(store.isCurrentServerOffline).toBe(false)
  })

  it('writes the status and reachability for the given project', () => {
    const store = useServerStore()
    const status: ServerStatus = { online: 2, max: 20, version: '1.20.1' }

    store.setServerStatus('Alpha', status)
    store.setReachable('Alpha', false)
    expect(store.serverStatus).toEqual(status)
    expect(store.isServerReachable).toBe(false)

    store.setServerStatus('Alpha', null)
    store.setReachable('Alpha', true)
    expect(store.serverStatus).toBeNull()
    expect(store.isServerReachable).toBe(true)
  })

  it('does not show the status of another project under the current one', () => {
    const store = useServerStore()
    const beta: ServerStatus = { online: 5, max: 20, version: '1.20.1' }

    store.setServerStatus('Beta', beta)
    store.setReachable('Beta', true)

    expect(store.serverStatus).toBeNull()
    expect(store.isServerReachable).toBeNull()

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.serverStatus).toEqual(beta)
    expect(store.isServerReachable).toBe(true)
  })

  it('clears only the requested project when the status becomes unknown', () => {
    const store = useServerStore()
    const status: ServerStatus = { online: 1, max: 10, version: '1.20.1' }
    store.setServerStatus('Alpha', status)
    store.setServerStatus('Beta', status)

    store.setServerStatus('Alpha', null)
    store.setReachable('Alpha', null)

    expect(store.serverStatus).toBeNull()
    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.serverStatus).toEqual(status)
  })

  it('reports the current server offline only for a reachable check that failed on an online project of a server build', () => {
    const core = useCoreStore()
    const store = useServerStore()
    core.setProjectConfig(makeProjectConfig({ projectName: 'Alpha', online: true }))
    store.setReachable('Alpha', false)
    expect(store.isCurrentServerOffline).toBe(true)

    store.setReachable('Alpha', true)
    expect(store.isCurrentServerOffline).toBe(false)

    store.setReachable('Alpha', null)
    expect(store.isCurrentServerOffline).toBe(false)

    store.setReachable('Alpha', false)
    core.offlineBuild = true
    expect(store.isCurrentServerOffline).toBe(false)

    core.offlineBuild = false
    core.setProjectConfig(makeProjectConfig({ projectName: 'Alpha', online: false }))
    expect(store.isCurrentServerOffline).toBe(false)
  })

  it('keeps the offline flag per project', () => {
    const core = useCoreStore()
    const store = useServerStore()
    core.setProjectConfig(makeProjectConfig({ projectName: 'Alpha', online: true }))
    core.setProjectConfig(makeProjectConfig({ projectName: 'Beta', online: true }))
    store.setReachable('Alpha', false)
    store.setReachable('Beta', true)

    expect(store.isCurrentServerOffline).toBe(true)
    setProjectScope(core, 'Beta', ['Alpha', 'Beta'])
    expect(store.isCurrentServerOffline).toBe(false)
  })
})
