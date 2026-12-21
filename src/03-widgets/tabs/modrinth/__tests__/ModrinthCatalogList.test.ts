import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { formatCount, formatNumber, type ModrinthSearchHit } from '@/06-shared'
import { MODRINTH_DOWNLOAD_FORMS } from '@/04-features'

import ModrinthCatalogList from '../ModrinthCatalogList.vue'
import ModrinthRow from '../ModrinthRow.vue'

const readSource = (path: string): string => readFileSync(join(process.cwd(), path), 'utf-8')

const makeHit = (id: string, overrides: Partial<ModrinthSearchHit> = {}): ModrinthSearchHit => ({
  project_id: id,
  project_type: 'mod',
  slug: id,
  author: 'Автор',
  title: id,
  description: `${id} описание`,
  categories: [],
  downloads: 1_500,
  follows: 0,
  icon_url: null,
  date_created: null,
  date_modified: null,
  latest_version: null,
  license: null,
  client_side: null,
  server_side: null,
  ...overrides,
})

type CatalogProps = {
  hits: ModrinthSearchHit[]
  total: number
  versionNumbers: Record<string, string>
  searchVersionsFailed: boolean
  isSearching: boolean
  searchError: string
  actionError: string
  installedError: string
  isLoadingInstalled: boolean
  installedIds: Set<string>
  updates: Record<string, string>
  installingId: string | null
}

const mountCatalog = (overrides: Partial<CatalogProps> = {}) =>
  mount(ModrinthCatalogList, {
    props: {
      hits: [],
      total: 0,
      versionNumbers: {},
      searchVersionsFailed: false,
      isSearching: false,
      searchError: '',
      actionError: '',
      installedError: '',
      isLoadingInstalled: false,
      installedIds: new Set<string>(),
      updates: {},
      installingId: null,
      ...overrides,
    } satisfies CatalogProps,
  })

type CatalogWrapper = ReturnType<typeof mountCatalog>

const normalizedText = (wrapper: CatalogWrapper): string =>
  wrapper.text().replace(/\s+/g, ' ').trim()

const collapsed = (value: string): string => value.replace(/\s+/g, ' ').trim()

const deepestWithText = (wrapper: CatalogWrapper, text: string): Element | undefined => {
  const root = wrapper.element as Element
  const matches = Array.from(root.querySelectorAll('*'))
    .filter((node) => (node.textContent ?? '').replace(/\s+/g, ' ').trim() === text)
  return matches[matches.length - 1]
}

const buttonByText = (wrapper: CatalogWrapper, label: string) =>
  wrapper.findAll('button').find((button) => button.text().trim() === label)

const alertsWith = (wrapper: CatalogWrapper, text: string) =>
  wrapper.findAll('[role="alert"]').filter((node) => node.text().includes(text))

describe('ModrinthCatalogList', () => {
  it('TC-16: shows the empty search state with its heading and hint', () => {
    const wrapper = mountCatalog()

    expect(deepestWithText(wrapper, 'Ничего не найдено')).toBeDefined()
    expect(deepestWithText(wrapper, 'Измените запрос или выберите другие категории')).toBeDefined()
    expect(wrapper.findAllComponents(ModrinthRow)).toHaveLength(0)

    wrapper.unmount()
  })

  it('shows the found total and feeds every row with its catalog state', () => {
    const hit = makeHit('sodium')
    const wrapper = mountCatalog({
      hits: [hit],
      total: 4242,
      versionNumbers: { sodium: '1.2.3' },
      installedIds: new Set(['sodium']),
      updates: { sodium: '1.2.4' },
    })

    expect(normalizedText(wrapper)).toContain(collapsed(`Найдено: ${formatNumber(4242)}`))

    const row = wrapper.getComponent(ModrinthRow)
    expect(row.props('variant')).toBe('catalog')
    expect(row.props('title')).toBe('sodium')
    expect(row.props('description')).toBe('sodium описание')
    expect(row.props('versionText')).toBe('1.2.3')
    expect(row.props('updateVersion')).toBe('1.2.4')
    expect(row.props('isInstalled')).toBe(true)
    expect(row.props('isBusyAny')).toBe(false)
    expect(row.props('metaText')).toContain('Автор')

    wrapper.unmount()
  })

  it('TC-6: renders the catalog row with icon, version, description, downloads, author and actions', async () => {
    const hit = makeHit('sodium', {
      title: 'Sodium',
      description: 'Быстрый рендер',
      author: 'jellysquid3',
      downloads: 1_200,
    })
    const wrapper = mountCatalog({
      hits: [hit],
      total: 1,
      versionNumbers: { sodium: '1.2.3' },
    })

    const row = wrapper.getComponent(ModrinthRow)
    expect(row.find('.modrinth-icon').exists()).toBe(true)
    const text = normalizedText(wrapper)
    expect(text).toContain('Sodium')
    expect(text).toContain('1.2.3')
    expect(text).toContain('Быстрый рендер')
    expect(text).toContain(collapsed(formatCount(1_200, MODRINTH_DOWNLOAD_FORMS)))
    expect(text).toContain('jellysquid3')

    const details = buttonByText(wrapper, 'Подробнее')
    expect(details).toBeDefined()
    expect(buttonByText(wrapper, 'Скачать')).toBeDefined()

    await details?.trigger('click')
    expect(wrapper.emitted('details')?.[0]).toEqual([hit])

    wrapper.unmount()
  })

  it('TC-6: draws the row mod icon at 44', () => {
    const rowSource = readSource('src/03-widgets/tabs/modrinth/ModrinthRow.vue')
    const iconSource = readSource('src/03-widgets/tabs/modrinth/ModrinthIcon.vue')
    const colorsSource = readSource('src/01-app/assets/colors.scss')
    const smallIconToken = colorsSource.match(/--modrinth-icon-size-sm:\s*(\d+)px/)?.[1]
    const combined = `${rowSource}\n${iconSource}`
    const usesFortyFour = combined.includes('44px')
      || combined.includes('--control-icon-area')
      || (combined.includes('--modrinth-icon-size-sm') && smallIconToken === '44')

    expect(usesFortyFour).toBe(true)
  })

  it('TC-6: shows the update action and the available version for an installed mod', () => {
    const hit = makeHit('sodium')
    const wrapper = mountCatalog({
      hits: [hit],
      total: 1,
      versionNumbers: { sodium: '1.0.0' },
      installedIds: new Set(['sodium']),
      updates: { sodium: '2.0.0' },
    })

    expect(normalizedText(wrapper)).toContain('Доступно: 2.0.0')
    expect(buttonByText(wrapper, 'Подробнее')).toBeDefined()
    expect(buttonByText(wrapper, 'Обновить')).toBeDefined()
    expect(buttonByText(wrapper, 'Скачать')).toBeUndefined()
    expect(normalizedText(wrapper)).not.toContain('Установлен')

    wrapper.unmount()
  })

  it('TC-6: marks an installed mod without an update as installed', () => {
    const hit = makeHit('sodium')
    const wrapper = mountCatalog({
      hits: [hit],
      total: 1,
      versionNumbers: { sodium: '1.0.0' },
      installedIds: new Set(['sodium']),
      updates: {},
    })

    expect(deepestWithText(wrapper, 'Установлен')).toBeDefined()
    expect(buttonByText(wrapper, 'Подробнее')).toBeDefined()
    expect(buttonByText(wrapper, 'Обновить')).toBeUndefined()
    expect(buttonByText(wrapper, 'Скачать')).toBeUndefined()
    expect(normalizedText(wrapper)).not.toContain('Доступно')

    wrapper.unmount()
  })

  it('TC-14: shows six row skeletons and the total skeleton on the first search', () => {
    const wrapper = mountCatalog({ isSearching: true })

    expect(wrapper.findAll('.modrinth-row')).toHaveLength(6)
    expect(wrapper.find('.skeleton').exists()).toBe(true)
    expect(wrapper.get('.modrinth-catalog__list').attributes('aria-hidden')).toBe('true')
    expect(wrapper.get('.modrinth-catalog__summary').attributes('aria-hidden')).toBe('true')
    expect(normalizedText(wrapper)).not.toContain('Найдено')
    expect(deepestWithText(wrapper, 'Ничего не найдено')).toBeUndefined()

    wrapper.unmount()
  })

  it('marks the busy row while its install is running', () => {
    const wrapper = mountCatalog({ hits: [makeHit('sodium')], installingId: 'sodium' })

    const row = wrapper.getComponent(ModrinthRow)
    expect(row.props('isBusy')).toBe(true)
    expect(row.props('isBusyAny')).toBe(true)

    wrapper.unmount()
  })

  it('TC-15: shows the search error banner with a retry action instead of the list', () => {
    const wrapper = mountCatalog({ searchError: 'Не удалось выполнить поиск Modrinth' })

    expect(alertsWith(wrapper, 'Не удалось выполнить поиск Modrinth')).toHaveLength(1)
    expect(buttonByText(wrapper, 'Повторить')).toBeDefined()
    expect(wrapper.findAllComponents(ModrinthRow)).toHaveLength(0)

    wrapper.unmount()
  })

	  it('TC-15: shows the action error banner above the list without a retry button', () => {
	    const wrapper = mountCatalog({
	      hits: [makeHit('sodium')],
	      actionError: 'Не удалось установить мод',
	    })

	    const alert = alertsWith(wrapper, 'Не удалось установить мод')
	    expect(alert).toHaveLength(1)
	    expect(alert[0]?.findAll('button')).toHaveLength(0)
	    expect(buttonByText(wrapper, 'Повторить')).toBeUndefined()
	    expect(wrapper.findAllComponents(ModrinthRow)).toHaveLength(1)

	    wrapper.unmount()
	  })

	  it('TC-1: retries the installed-list load from the catalog error banner', async () => {
	    const wrapper = mountCatalog({ installedError: 'Не удалось загрузить список установленных модов' })

	    const [alert] = alertsWith(wrapper, 'Не удалось загрузить список установленных модов')
	    expect(alert).toBeDefined()
	    const retry = alert?.findAll('button').find((button) => button.text().trim() === 'Повторить')
	    expect(retry).toBeDefined()

	    await retry?.trigger('click')
	    expect(wrapper.emitted('retry-installed')).toHaveLength(1)
	    expect(wrapper.emitted('retry-search')).toBeUndefined()

	    wrapper.unmount()
	  })

	  it('TC-1: disables the installed-list retry and shows its spinner while isLoadingInstalled', () => {
	    const wrapper = mountCatalog({
	      installedError: 'Не удалось загрузить список установленных модов',
	      isLoadingInstalled: true,
	    })

	    const [alert] = alertsWith(wrapper, 'Не удалось загрузить список установленных модов')
	    expect(alert).toBeDefined()
	    const retry = alert?.findAll('button').find((button) => button.text().trim() === 'Повторить')
	    expect(retry).toBeDefined()
	    expect(retry?.attributes('disabled')).toBeDefined()
	    expect(retry?.attributes('aria-busy')).toBe('true')
	    expect(retry?.find('.btn__spinner').exists()).toBe(true)

	    wrapper.unmount()
	  })

  it('TC-15: surfaces the search, action and installed-list errors', () => {
    const messages = [
      'Не удалось выполнить поиск Modrinth',
      'Не удалось установить мод',
      'Не удалось загрузить список установленных модов',
    ]
    const wrapper = mountCatalog({
      searchError: messages[0] ?? '',
      actionError: messages[1] ?? '',
      installedError: messages[2] ?? '',
    })

    for (const message of messages) {
      expect(alertsWith(wrapper, message), message).toHaveLength(1)
    }

    wrapper.unmount()
  })

	  it('TC-15: prints the same error from two sources only once', async () => {
	    const message = 'моды Modrinth требуют загрузчик модов: выберите Fabric, Forge или NeoForge для профиля'
	    const wrapper = mountCatalog({ searchError: message, installedError: message })

	    expect(alertsWith(wrapper, message)).toHaveLength(1)

	    const retry = buttonByText(wrapper, 'Повторить')
	    expect(retry).toBeDefined()
	    await retry?.trigger('click')

	    expect(wrapper.emitted('retry-search')).toHaveLength(1)
	    expect(wrapper.emitted('retry-installed')).toHaveLength(1)

	    wrapper.unmount()
	  })

	  it('TC-3: retrying the search error alone keeps retrying the search only', async () => {
	    const wrapper = mountCatalog({ searchError: 'Не удалось выполнить поиск Modrinth' })

	    const retry = buttonByText(wrapper, 'Повторить')
	    expect(retry).toBeDefined()
	    await retry?.trigger('click')

	    expect(wrapper.emitted('retry-search')).toHaveLength(1)
	    expect(wrapper.emitted('retry-installed')).toBeUndefined()

	    wrapper.unmount()
	  })

  it('warns about missing version numbers only while the search itself succeeded', async () => {
    const wrapper = mountCatalog({ searchVersionsFailed: true })
    expect(normalizedText(wrapper)).toContain(
      'Версии модов не загрузились, значки версий могут отсутствовать',
    )

    await wrapper.setProps({ searchError: 'Не удалось выполнить поиск Modrinth' })
    expect(normalizedText(wrapper)).not.toContain(
      'Версии модов не загрузились, значки версий могут отсутствовать',
    )

    wrapper.unmount()
  })

  it('passes the row actions up with the project they belong to', () => {
    const hit = makeHit('sodium')
    const wrapper = mountCatalog({ hits: [hit] })

    const row = wrapper.getComponent(ModrinthRow)
    row.vm.$emit('install')
    row.vm.$emit('details')

    expect(wrapper.emitted('install')?.[0]).toEqual([hit])
    expect(wrapper.emitted('details')?.[0]).toEqual([hit])

    wrapper.unmount()
  })
})
