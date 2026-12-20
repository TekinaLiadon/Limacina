import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useServerStore } from '@/05-entities'
import type { ServerStatus } from '@/06-shared'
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
})
