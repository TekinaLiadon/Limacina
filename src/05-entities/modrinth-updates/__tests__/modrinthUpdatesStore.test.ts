import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useModrinthUpdatesStore } from '@/05-entities'
import { setProjectScope } from '@/test-support/projectScope'

describe('useModrinthUpdatesStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
  })

  it('TC-18: starts with zero available updates', () => {
    const store = useModrinthUpdatesStore()

    expect(store.updateCount).toBe(0)
  })

  it('TC-18: stores the number of available updates for the current project', () => {
    const store = useModrinthUpdatesStore()

    store.setCount('Alpha', 3)
    expect(store.updateCount).toBe(3)

    store.setCount('Alpha', 7)
    expect(store.updateCount).toBe(7)
  })

  it('TC-18: drops to zero when setCount receives zero', () => {
    const store = useModrinthUpdatesStore()
    store.setCount('Alpha', 2)

    store.setCount('Alpha', 0)

    expect(store.updateCount).toBe(0)
  })

  it('TC-18: does not show the count of another project', () => {
    const store = useModrinthUpdatesStore()
    store.setCount('Beta', 4)

    expect(store.updateCount).toBe(0)

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.updateCount).toBe(4)
  })

  it('TC-18: resets only the requested project count', () => {
    const store = useModrinthUpdatesStore()
    store.setCount('Alpha', 5)
    store.setCount('Beta', 2)

    store.reset('Alpha')

    expect(store.updateCount).toBe(0)
    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.updateCount).toBe(2)
  })
})
