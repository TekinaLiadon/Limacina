import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import type { OptionalModEntry } from '@/06-shared'
import { useCoreStore, useOptionalModsStore } from '@/05-entities'
import { setProjectScope } from '@/test-support/projectScope'

const makeEntry = (path: string): OptionalModEntry => ({
  path,
  hash: `sha1-${path}`,
})

describe('useOptionalModsStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
  })

  it('starts with no list while nothing was fetched', () => {
    const store = useOptionalModsStore()
    expect(store.list).toBeNull()
  })

  it('keeps the fetched entries under their file names', () => {
    const store = useOptionalModsStore()
    store.setList('Alpha', [makeEntry('optional-mods/b.jar'), makeEntry('optional-mods/a.jar')])

    expect(store.list).toEqual([
      { path: 'optional-mods/b.jar', hash: 'sha1-optional-mods/b.jar' },
      { path: 'optional-mods/a.jar', hash: 'sha1-optional-mods/a.jar' },
    ])
  })

  it('accepts an empty list as a valid no-mods answer', () => {
    const store = useOptionalModsStore()
    store.setList('Alpha', [])

    expect(store.list).toEqual([])
  })

  it('copies the incoming entries instead of holding the caller array', () => {
    const store = useOptionalModsStore()
    const entries = [makeEntry('optional-mods/a.jar')]
    store.setList('Alpha', entries)
    entries.push(makeEntry('optional-mods/late.jar'))

    expect(store.list).toHaveLength(1)
  })

  it('shows only the list of the current project', () => {
    const store = useOptionalModsStore()
    store.setList('Alpha', [makeEntry('optional-mods/a.jar')])
    store.setList('Beta', [makeEntry('optional-mods/b.jar')])

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.list?.map((entry) => entry.path)).toEqual(['optional-mods/b.jar'])
  })

  it('does not show the list of a project that was never fetched', () => {
    const store = useOptionalModsStore()
    store.setList('Alpha', [makeEntry('optional-mods/a.jar')])

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])

    expect(store.list).toBeNull()
  })

  it('drops only the requested project list back to the not-fetched state on reset', () => {
    const store = useOptionalModsStore()
    store.setList('Alpha', [makeEntry('optional-mods/a.jar')])
    store.setList('Beta', [makeEntry('optional-mods/b.jar')])

    store.reset('Alpha')

    expect(store.list).toBeNull()
    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.list).toHaveLength(1)
  })
})
