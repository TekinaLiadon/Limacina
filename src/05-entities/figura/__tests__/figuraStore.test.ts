import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import type { FiguraAvatarEntry } from '@/06-shared'
import { useCoreStore, useFiguraStore } from '@/05-entities'
import { setProjectScope } from '@/test-support/projectScope'

const makeEntry = (name: string, hasModel = true): FiguraAvatarEntry => ({
  name,
  authors: ['tekina'],
  description: `${name} avatar`,
  hasModel,
  hasTexture: false,
})

describe('useFiguraStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
  })

  it('starts with no list and no selection', () => {
    const store = useFiguraStore()

    expect(store.list).toBeNull()
    expect(store.selectedName).toBeNull()
    expect(store.isListLoading).toBe(false)
    expect(store.listError).toBe('')
  })

  it('keeps the fetched avatars in the given order', () => {
    const store = useFiguraStore()
    store.setList('Alpha', [makeEntry('alpha'), makeEntry('beta')])

    expect(store.list?.map((entry) => entry.name)).toEqual(['alpha', 'beta'])
  })

  it('accepts an empty list as a valid no-avatars answer', () => {
    const store = useFiguraStore()
    store.setList('Alpha', [])

    expect(store.list).toEqual([])
  })

  it('copies the incoming entries instead of holding the caller array', () => {
    const store = useFiguraStore()
    const entries = [makeEntry('alpha')]
    store.setList('Alpha', entries)
    entries.push(makeEntry('late'))

    expect(store.list).toHaveLength(1)
  })

  it('selects an avatar by its folder name', () => {
    const store = useFiguraStore()
    store.setList('Alpha', [makeEntry('alpha'), makeEntry('beta')])
    store.select('Alpha', 'beta')

    expect(store.selectedName).toBe('beta')
  })

  it('replaces the list without touching the selection', () => {
    const store = useFiguraStore()
    store.setList('Alpha', [makeEntry('alpha')])
    store.select('Alpha', 'alpha')

    store.setList('Alpha', [makeEntry('beta')])

    expect(store.list?.map((entry) => entry.name)).toEqual(['beta'])
    expect(store.selectedName).toBe('alpha')
  })

  it('clears the selection explicitly', () => {
    const store = useFiguraStore()
    store.select('Alpha', 'alpha')

    store.select('Alpha', null)

    expect(store.selectedName).toBeNull()
  })

  it('does not show the list or the selection of another project', () => {
    const store = useFiguraStore()
    store.setList('Alpha', [makeEntry('alpha')])
    store.select('Alpha', 'alpha')
    store.setList('Beta', [makeEntry('beta')])
    store.select('Beta', 'beta')

    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.list?.map((entry) => entry.name)).toEqual(['beta'])
    expect(store.selectedName).toBe('beta')

    setProjectScope(useCoreStore(), 'Alpha', ['Alpha', 'Beta'])
    expect(store.list?.map((entry) => entry.name)).toEqual(['alpha'])
    expect(store.selectedName).toBe('alpha')
  })

  it('drops only the requested project list and selection on reset', () => {
    const store = useFiguraStore()
    store.setList('Alpha', [makeEntry('alpha')])
    store.select('Alpha', 'alpha')
    store.setList('Beta', [makeEntry('beta')])

    store.reset('Alpha')

    expect(store.list).toBeNull()
    expect(store.selectedName).toBeNull()
    setProjectScope(useCoreStore(), 'Beta', ['Alpha', 'Beta'])
    expect(store.list).toHaveLength(1)
  })
})
