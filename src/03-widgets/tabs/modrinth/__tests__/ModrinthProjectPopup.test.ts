import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import {
  formatDate,
  type ModrinthProjectDetails,
  type ModrinthSearchHit,
  type ModrinthVersion,
} from '@/06-shared'
import ModrinthProjectPopup from '../ModrinthProjectPopup.vue'


const makeHit = (): ModrinthSearchHit => ({
  project_id: 'p-1',
  project_type: 'mod',
  slug: null,
  author: 'jellysquid3',
  title: 'Sodium',
  description: 'Быстрый рендер',
  categories: [],
  downloads: 10,
  follows: 5,
  icon_url: null,
  date_created: null,
  date_modified: null,
  latest_version: '0.6.9',
  license: null,
  client_side: null,
  server_side: null,
})

const makeVersion = (index: number): ModrinthVersion => ({
  id: `v-${index + 1}`,
  project_id: 'p-1',
  name: `Sodium ${index + 1}`,
  version_number: index === 0 ? '0.6.9' : `${index + 1}.0`,
  changelog: index === 0 ? 'Исправлена утечка памяти' : null,
  dependencies: [],
  game_versions: ['1.20.1'],
  loaders: ['fabric'],
  version_type: 'release',
  date_published: null,
  downloads: 10,
  featured: false,
  files: [],
})

const makeDetails = (): ModrinthProjectDetails => ({
  project: {
    id: 'p-1',
    slug: null,
    project_type: 'mod',
    title: 'Sodium',
    description: 'Быстрый рендер',
    body: 'Полное описание мода',
    categories: ['optimization'],
    downloads: 10,
    follows: 5,
    icon_url: null,
    date_created: '2023-03-12T12:00:00Z',
    date_modified: '2026-12-02T12:00:00Z',
    license: { id: 'LGPL-3.0', name: 'LGPL-3.0', url: null },
    client_side: 'required',
    server_side: 'optional',
    source_url: 'https://github.com/example/sodium',
    issues_url: 'https://github.com/example/sodium/issues',
    wiki_url: 'https://wiki.example/sodium',
    discord_url: 'https://discord.gg/example',
  },
  versions: [makeVersion(0), makeVersion(1)],
  versions_failed: false,
})

type PopupOverrides = Partial<{
  isBusy: boolean
  isBusyAny: boolean
  isInstalled: boolean
  actionError: string
  details: ModrinthProjectDetails | null
  installingVersionId: string | null
  isLoading: boolean
  loadError: string
}>

const mountPopup = (visible: boolean, overrides: PopupOverrides = {}) =>
  mount(ModrinthProjectPopup, {
    props: {
      visible,
      hit: makeHit(),
      details: makeDetails(),
      isLoading: false,
      loadError: '',
      isInstalled: false,
      updateVersion: '',
      isBusy: false,
      isBusyAny: false,
      actionError: '',
      installingVersionId: null,
      ...overrides,
    },
    global: { stubs: { teleport: true } },
  })

type PopupWrapper = ReturnType<typeof mountPopup>

const buttonByText = (wrapper: PopupWrapper, label: string) =>
  wrapper.findAll('button').find((button) => button.text().trim() === label)

const normalizedText = (wrapper: PopupWrapper): string =>
  wrapper.text().replace(/\s+/g, ' ').trim()

describe('ModrinthProjectPopup', () => {
  beforeEach((): void => {
    setActivePinia(createPinia())
  })

  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('TC-11: shows the preloader while the project details are loading', () => {
    const wrapper = mountPopup(true, { isLoading: true, details: null })

    expect(wrapper.find('.preloader').exists()).toBe(true)

    wrapper.unmount()
  })

  it('TC-11: shows the load error and a retry action', async () => {
    const wrapper = mountPopup(true, {
      details: null,
      loadError: 'Не удалось загрузить информацию о моде',
    })

    expect(normalizedText(wrapper)).toContain('Не удалось загрузить информацию о моде')
    const retry = buttonByText(wrapper, 'Повторить')
    expect(retry).toBeDefined()

    const before = Object.keys(wrapper.emitted()).length
    await retry?.trigger('click')
    expect(Object.keys(wrapper.emitted()).length).toBeGreaterThan(before)

    wrapper.unmount()
  })

  it('TC-11: renders metadata, header badges, versions and footer links per frame', async () => {
    const wrapper = mountPopup(true)
    const head = wrapper.get('.modrinth-popup__head').text().toLowerCase()

    expect(head).toContain('sodium')
    expect(head).toContain('jellysquid3')
    expect(head).toContain('0.6.9')
    expect(head).toContain('fabric')
    expect(head).toContain('lgpl-3.0')
    expect(head).toContain('оптимизация')

    const text = normalizedText(wrapper)
    expect(text).toContain('Быстрый рендер')
    expect(text).toContain('Лицензия')
    expect(text).toContain('LGPL-3.0')
    expect(text).toContain('Создан')
    expect(text).toContain(formatDate('2023-03-12T12:00:00Z'))
    expect(text).toContain('Обновлён')
    expect(text).toContain(formatDate('2026-12-02T12:00:00Z'))
    expect(text).toContain('Версии (2)')

    for (const label of ['Исходный код', 'Сообщить об ошибке', 'Вики', 'Discord']) {
      expect(buttonByText(wrapper, label), label).toBeDefined()
    }

    const close = buttonByText(wrapper, 'Закрыть')
    expect(close).toBeDefined()
    await close?.trigger('click')
    expect(wrapper.emitted('close')).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-11: shows the changelog content after expanding it', async () => {
    const wrapper = mountPopup(true)
    const toggle = buttonByText(wrapper, 'Изменения')
    expect(toggle).toBeDefined()

    await toggle?.trigger('click')

    expect(normalizedText(wrapper)).toContain('Исправлена утечка памяти')
    expect(wrapper.text()).toContain('Скрыть изменения')

    wrapper.unmount()
  })

  it('collapses the expanded changelog when the same project popup reopens', async () => {
    const wrapper = mountPopup(true)
    const toggle = wrapper.findAll('button').find((button) => button.text() === 'Изменения')
    expect(toggle).toBeDefined()

    await toggle?.trigger('click')
    expect(wrapper.text()).toContain('Скрыть изменения')

    await wrapper.setProps({ visible: false })
    await wrapper.setProps({ visible: true })

    expect(wrapper.findAll('button').some((button) => button.text() === 'Изменения')).toBe(true)
    expect(wrapper.text()).not.toContain('Скрыть изменения')

    wrapper.unmount()
  })

  it('offers an install action per version and emits its id', async () => {
    const wrapper = mountPopup(true)
    const installButtons = wrapper.findAll('button').filter((button) => button.text() === 'Установить')
    expect(installButtons).toHaveLength(2)

    await installButtons[1]?.trigger('click')

    expect(wrapper.emitted('install-version')).toEqual([['v-2']])

    wrapper.unmount()
  })

  it('disables version installs while any install runs and shows the action error', async () => {
    const wrapper = mountPopup(true, { isBusyAny: true })

    const installButtons = wrapper.findAll('button').filter((button) => button.text() === 'Установить')
    expect(installButtons).toHaveLength(2)
    for (const button of installButtons) {
      expect(button.attributes('disabled')).toBeDefined()
    }

    await wrapper.setProps({ isBusyAny: false, actionError: 'Версия несовместима с профилем' })
    expect(wrapper.text()).toContain('Версия несовместима с профилем')
    expect(wrapper.find('.modrinth-popup__action-error').exists()).toBe(true)

    wrapper.unmount()
  })

  it('shows the spinner on the installing version row while other versions stay disabled', () => {
    const wrapper = mountPopup(true, {
      isInstalled: true,
      isBusy: true,
      isBusyAny: true,
      installingVersionId: 'v-1',
    })

    const installButtons = wrapper.findAll('.modrinth-popup__version-install')
    expect(installButtons).toHaveLength(2)
    expect(installButtons[0]?.attributes('aria-busy')).toBe('true')
    expect(installButtons[0]?.find('.btn__spinner').exists()).toBe(true)
    expect(installButtons[1]?.attributes('aria-busy')).toBe('false')
    expect(installButtons[1]?.find('.btn__spinner').exists()).toBe(false)
    expect(installButtons[1]?.attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('clears busy state from version rows after the install finishes and keeps emitting ids', async () => {
    const wrapper = mountPopup(true, { installingVersionId: null })

    const installButtons = wrapper.findAll('.modrinth-popup__version-install')
    expect(installButtons).toHaveLength(2)
    for (const button of installButtons) {
      expect(button.attributes('aria-busy')).toBe('false')
      expect(button.find('.btn__spinner').exists()).toBe(false)
      expect(button.attributes('disabled')).toBeUndefined()
    }

    await installButtons[1]?.trigger('click')
    expect(wrapper.emitted('install-version')).toEqual([['v-2']])

    wrapper.unmount()
  })

  it('renders the first chunk of versions and reveals the rest via «Показать ещё»', async () => {
    const details = makeDetails()
    details.versions = Array.from({ length: 25 }, (_, index) => makeVersion(index))
    const wrapper = mountPopup(true, { details })

    expect(wrapper.findAll('.modrinth-popup__version')).toHaveLength(20)
    expect(wrapper.text()).toContain('Версии (25)')

    const moreButton = wrapper.findAll('button').find((button) => button.text().includes('Показать ещё'))
    expect(moreButton).toBeDefined()
    expect(moreButton?.text()).toContain('5')

    await moreButton?.trigger('click')

    expect(wrapper.findAll('.modrinth-popup__version')).toHaveLength(25)
    expect(wrapper.findAll('button').some((button) => button.text().includes('Показать ещё'))).toBe(false)

    wrapper.unmount()
  })

  it('shows no «Показать ещё» button when all versions fit the first chunk', () => {
    const details = makeDetails()
    details.versions = Array.from({ length: 20 }, (_, index) => makeVersion(index))
    const wrapper = mountPopup(true, { details })

    expect(wrapper.findAll('.modrinth-popup__version')).toHaveLength(20)
    expect(wrapper.findAll('button').some((button) => button.text().includes('Показать ещё'))).toBe(false)

    wrapper.unmount()
  })

  it('resets the version limit when the same popup reopens', async () => {
    const details = makeDetails()
    details.versions = Array.from({ length: 25 }, (_, index) => makeVersion(index))
    const wrapper = mountPopup(true, { details })

    const moreButton = wrapper.findAll('button').find((button) => button.text().includes('Показать ещё'))
    await moreButton?.trigger('click')
    expect(wrapper.findAll('.modrinth-popup__version')).toHaveLength(25)

    await wrapper.setProps({ visible: false })
    await wrapper.setProps({ visible: true })

    expect(wrapper.findAll('.modrinth-popup__version')).toHaveLength(20)
    expect(wrapper.findAll('button').some((button) => button.text().includes('Показать ещё'))).toBe(true)

    wrapper.unmount()
  })
})
