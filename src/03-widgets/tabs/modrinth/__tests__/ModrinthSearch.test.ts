import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { beforeEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { Dropdown, MultiSelect } from '@/06-shared'
import { MODRINTH_CATEGORIES, MODRINTH_SORTS } from '@/04-features'
import { stubMatchMedia } from '@/test-support/dom'
import ModrinthSearch from '../ModrinthSearch.vue'

const searchStyle = ((): string => {
  const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/modrinth/ModrinthSearch.vue'), 'utf-8')
  return source.slice(source.indexOf('<style'), source.indexOf('</style>'))
})()

type SearchProps = {
  query: string
  sort: string
  categories: string[]
  isSearching: boolean
}

const mountSearch = (overrides: Partial<SearchProps> = {}) =>
  mount(ModrinthSearch, {
    props: {
      query: '',
      sort: 'relevance',
      categories: [],
      isSearching: false,
      ...overrides,
    } satisfies SearchProps,
  })

const buttonByText = (wrapper: ReturnType<typeof mountSearch>, label: string) =>
  wrapper.findAll('button').find((button) => button.text().trim() === label)

describe('ModrinthSearch', () => {
  beforeEach((): void => {
    stubMatchMedia()
  })

  it('TC-4: maps every sort and category option from the Modrinth registries', () => {
    const wrapper = mountSearch()

    const sortOptions = wrapper.getComponent(Dropdown).props('options')
    expect(sortOptions).toEqual(MODRINTH_SORTS)
    expect(sortOptions).toContainEqual({ title: 'По загрузкам', value: 'downloads' })

    const categoryOptions = wrapper.getComponent(MultiSelect).props('options')
    expect(categoryOptions).toEqual(MODRINTH_CATEGORIES)
    expect(categoryOptions).toContainEqual({ title: 'Оптимизация', value: 'optimization' })

    wrapper.unmount()
  })

  it('TC-4: passes sort and category changes up to the feature', async () => {
    const wrapper = mountSearch()

    wrapper.getComponent(Dropdown).vm.$emit('update:modelValue', 'downloads')
    expect(wrapper.emitted('update:sort')?.[0]).toEqual(['downloads'])

    wrapper.getComponent(MultiSelect).vm.$emit('update:modelValue', ['optimization'])
    expect(wrapper.emitted('update:categories')?.[0]).toEqual([['optimization']])

    wrapper.unmount()
  })

  it('TC-3: writes the query and searches on Enter and on the search button', async () => {
    const wrapper = mountSearch()

    const input = wrapper.get('input[placeholder="Поиск модов Modrinth"]')
    await input.setValue('sodium')
    expect(wrapper.emitted('update:query')?.[0]).toEqual(['sodium'])

    await input.trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('search')).toHaveLength(1)

    const searchButton = buttonByText(wrapper, 'Найти')
    expect(searchButton).toBeDefined()
    await searchButton?.trigger('click')
    expect(wrapper.emitted('search')).toHaveLength(2)

    wrapper.unmount()
  })

  it('TC-3: locks the search button and marks it busy while a request is running', () => {
    const wrapper = mountSearch({ isSearching: true })

    const button = buttonByText(wrapper, 'Найти')
    expect(button?.attributes('disabled')).toBeDefined()
    expect(button?.attributes('aria-busy')).toBe('true')

    wrapper.unmount()
  })

  it('TC-3: stretches the search field to twice the filter control width', () => {
    expect(searchStyle).toMatch(/flex:\s*0 1 calc\(var\(--filter-control-width\)\s*\*\s*2\)/)
  })
})
