import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { Button, type ModrinthInstalledMod } from '@/06-shared'

import ModrinthInstalled from '../ModrinthInstalled.vue'
import ModrinthRow from '../ModrinthRow.vue'

const makeInstalled = (
  id: string,
  overrides: Partial<ModrinthInstalledMod> = {},
): ModrinthInstalledMod => ({
  project_id: id,
  slug: id,
  title: id,
  icon_url: null,
  filename: `${id}.jar`,
  version_number: '1.0.0',
  sha1: '0'.repeat(40),
  ...overrides,
})

type InstalledProps = {
  mods: ModrinthInstalledMod[]
  updates: Record<string, string>
  installingId: string | null
  isLoading: boolean
  isOpeningFolder: boolean
  isCheckingUpdates: boolean
  isExporting: boolean
  actionError: string
  installedError: string
}

const mountInstalled = (overrides: Partial<InstalledProps> = {}) =>
  mount(ModrinthInstalled, {
    props: {
      mods: [],
      updates: {},
      installingId: null,
      isLoading: false,
      isOpeningFolder: false,
      isCheckingUpdates: false,
      isExporting: false,
      actionError: '',
      installedError: '',
      ...overrides,
    } satisfies InstalledProps,
  })

type InstalledWrapper = ReturnType<typeof mountInstalled>

const button = (wrapper: InstalledWrapper, label: string) =>
  wrapper.findAll('button').find((node) => node.text().trim() === label)

const normalizedText = (wrapper: InstalledWrapper): string =>
  wrapper.text().replace(/\s+/g, ' ').trim()

const deepestWithText = (wrapper: InstalledWrapper, text: string): Element | undefined => {
  const root = wrapper.element as Element
  const matches = Array.from(root.querySelectorAll('*'))
    .filter((node) => (node.textContent ?? '').replace(/\s+/g, ' ').trim() === text)
  return matches[matches.length - 1]
}

const alertsWith = (wrapper: InstalledWrapper, text: string) =>
  wrapper.findAll('[role="alert"]').filter((node) => node.text().includes(text))

describe('ModrinthInstalled', () => {
  it('TC-7: locks the update check and set save while nothing is installed', () => {
    const empty = mountInstalled()
    expect(button(empty, 'Открыть папку модов')?.attributes('disabled')).toBeUndefined()
    expect(button(empty, 'Проверить обновления')?.attributes('disabled')).toBeDefined()
    expect(button(empty, 'Сохранить набор')?.attributes('disabled')).toBeDefined()
    expect(button(empty, 'Импортировать набор')?.attributes('disabled')).toBeUndefined()

    const filled = mountInstalled({ mods: [makeInstalled('sodium')] })
    expect(button(filled, 'Проверить обновления')?.attributes('disabled')).toBeUndefined()
    expect(button(filled, 'Сохранить набор')?.attributes('disabled')).toBeUndefined()

    empty.unmount()
    filled.unmount()
  })

  it('TC-16: shows the empty installed state with the catalog action', async () => {
    const wrapper = mountInstalled()

    expect(deepestWithText(wrapper, 'Пока ничего не установлено')).toBeDefined()
    expect(deepestWithText(wrapper, 'Найдите моды в каталоге и установите первые')).toBeDefined()
    expect(wrapper.findAllComponents(ModrinthRow)).toHaveLength(0)

    const openCatalog = button(wrapper, 'Открыть каталог')
    expect(openCatalog).toBeDefined()
    expect(wrapper.findAllComponents(Button).map((node) => node.text())).toContain('Открыть каталог')
    await openCatalog?.trigger('click')
    expect(Object.keys(wrapper.emitted())).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-14: shows five row skeletons and keeps the toolbar while loading', () => {
    const wrapper = mountInstalled({ isLoading: true })

    expect(wrapper.findAll('.modrinth-row')).toHaveLength(5)
    expect(normalizedText(wrapper)).not.toContain('Пока ничего не установлено')
    expect(button(wrapper, 'Открыть папку модов')).toBeDefined()
    expect(button(wrapper, 'Проверить обновления')).toBeDefined()
    expect(button(wrapper, 'Сохранить набор')).toBeDefined()
    expect(button(wrapper, 'Импортировать набор')).toBeDefined()

    wrapper.unmount()
  })

  it('TC-7: renders the installed row with the file name, version and its actions', () => {
    const wrapper = mountInstalled({
      mods: [makeInstalled('sodium', { filename: 'sodium-fabric-1.0.0.jar', version_number: '1.0.0' })],
      updates: { sodium: '1.1.0' },
    })

    const text = normalizedText(wrapper)
    expect(text).toContain('sodium-fabric-1.0.0.jar')
    expect(text).toContain('1.0.0')
    expect(button(wrapper, 'Обновить')).toBeDefined()
    expect(button(wrapper, 'Удалить')).toBeDefined()

    wrapper.unmount()
  })

  it('feeds every installed row with its file, version and pending update', () => {
    const wrapper = mountInstalled({
      mods: [makeInstalled('sodium')],
      updates: { sodium: '1.1.0' },
      installingId: 'sodium',
    })

    const row = wrapper.getComponent(ModrinthRow)
    expect(row.props('variant')).toBe('installed')
    expect(row.props('isInstalled')).toBe(true)
    expect(row.props('metaText')).toBe('sodium.jar')
    expect(row.props('versionText')).toBe('1.0.0')
    expect(row.props('updateVersion')).toBe('1.1.0')
    expect(row.props('isBusy')).toBe(true)

    wrapper.unmount()
  })

  it('TC-8: marks the installing row as loading and locks the other rows and the toolbar', () => {
    const wrapper = mountInstalled({
      mods: [makeInstalled('sodium'), makeInstalled('lithium')],
      updates: { sodium: '1.1.0', lithium: '2.0.0' },
      installingId: 'sodium',
    })

    const rows = wrapper.findAllComponents(ModrinthRow)
    expect(rows).toHaveLength(2)
    expect(rows[0]?.props('isBusy')).toBe(true)
    expect(rows[0]?.props('isBusyAny')).toBe(true)
    expect(rows[1]?.props('isBusy')).toBe(false)
    expect(rows[1]?.props('isBusyAny')).toBe(true)

    const rowElements = wrapper.findAll('.modrinth-row')
    const sodiumRow = rowElements.find((row) => row.text().includes('sodium'))
    const lithiumRow = rowElements.find((row) => row.text().includes('lithium'))

    const sodiumUpdate = sodiumRow?.findAll('button').find((node) => node.text().trim() === 'Обновить')
    expect(sodiumUpdate?.attributes('aria-busy')).toBe('true')
    expect(sodiumUpdate?.attributes('disabled')).toBeDefined()
    expect(sodiumRow?.findAll('button').find((node) => node.text().trim() === 'Удалить')?.attributes('disabled')).toBeDefined()

    expect(lithiumRow?.findAll('button').find((node) => node.text().trim() === 'Обновить')?.attributes('disabled')).toBeDefined()
    expect(lithiumRow?.findAll('button').find((node) => node.text().trim() === 'Удалить')?.attributes('disabled')).toBeDefined()

    for (const label of ['Открыть папку модов', 'Проверить обновления', 'Сохранить набор', 'Импортировать набор']) {
      expect(button(wrapper, label)?.attributes('disabled'), label).toBeDefined()
    }

    wrapper.unmount()
  })

  it('TC-8: renders the new version after the installed list is refreshed', async () => {
    const wrapper = mountInstalled({
      mods: [makeInstalled('sodium', { version_number: '1.0.0' })],
      updates: { sodium: '1.1.0' },
    })
    expect(normalizedText(wrapper)).toContain('1.0.0')

    await wrapper.setProps({
      mods: [makeInstalled('sodium', { version_number: '1.1.0' })],
      updates: {},
      installingId: null,
    })

    expect(normalizedText(wrapper)).toContain('1.1.0')
    expect(normalizedText(wrapper)).not.toContain('1.0.0')

    wrapper.unmount()
  })

  it('TC-9: emits the uninstall action for the clicked mod', async () => {
    const wrapper = mountInstalled({ mods: [makeInstalled('sodium')] })

    await button(wrapper, 'Удалить')?.trigger('click')

    expect(wrapper.emitted('uninstall')?.[0]).toEqual(['sodium'])

    wrapper.unmount()
  })

  it('locks the running button and keeps the folder button available', () => {
    const wrapper = mountInstalled({ isCheckingUpdates: true })

    expect(button(wrapper, 'Проверить обновления')?.attributes('aria-busy')).toBe('true')
    expect(button(wrapper, 'Открыть папку модов')?.attributes('disabled')).toBeUndefined()

    wrapper.unmount()
  })

  it('TC-15: surfaces the action error as an alert and the load error with a retry', () => {
    const wrapper = mountInstalled({
      actionError: 'Не удалось удалить мод',
      installedError: 'Не удалось загрузить список установленных модов',
    })

    const alerts = alertsWith(wrapper, 'Не удалось удалить мод')
    expect(alerts).toHaveLength(1)
    expect(alerts[0]?.findAll('button')).toHaveLength(0)
    expect(wrapper.get('.load-error-row').text()).toContain('Не удалось загрузить список установленных модов')

    wrapper.unmount()
  })

  it('TC-15: prints the same error from two sources only once, through the retry row', () => {
    const message = 'моды Modrinth требуют загрузчик модов: выберите Fabric, Forge или NeoForge для профиля'
    const wrapper = mountInstalled({
      mods: [makeInstalled('sodium')],
      actionError: message,
      installedError: message,
    })

    expect(alertsWith(wrapper, message)).toHaveLength(1)
    expect(wrapper.findAll('.load-error-row')).toHaveLength(1)
    expect(wrapper.get('.load-error-row__text').text()).toBe(message)

    wrapper.unmount()
  })

  it('shows the load error with a retry action instead of the empty state', () => {
    const wrapper = mountInstalled({
      installedError: 'Не удалось загрузить список установленных модов',
    })

    expect(wrapper.get('.load-error-row__text').text()).toBe('Не удалось загрузить список установленных модов')
    expect(normalizedText(wrapper)).not.toContain('Пока ничего не установлено')
    expect(wrapper.find('.modrinth-installed__list').exists()).toBe(false)
    expect(wrapper.findAllComponents(ModrinthRow)).toHaveLength(0)

    wrapper.unmount()
  })

  it('keeps the retry row next to the stale list when the reload fails with mods installed', () => {
    const wrapper = mountInstalled({
      mods: [makeInstalled('sodium')],
      installedError: 'Не удалось загрузить список установленных модов',
    })

    expect(wrapper.find('.load-error-row').exists()).toBe(true)
    expect(wrapper.findAllComponents(ModrinthRow)).toHaveLength(1)

    wrapper.unmount()
  })

  it('hands the retry action up', async () => {
    const wrapper = mountInstalled({
      installedError: 'Не удалось загрузить список установленных модов',
    })

    await button(wrapper, 'Повторить')?.trigger('click')
    expect(wrapper.emitted('retry-installed')).toHaveLength(1)

    wrapper.unmount()
  })

  it('swaps the error row for skeletons while the retry reloads', async () => {
    const wrapper = mountInstalled({
      installedError: 'Не удалось загрузить список установленных модов',
    })

    await wrapper.setProps({ installedError: '', isLoading: true })

    expect(wrapper.find('.load-error-row').exists()).toBe(false)
    expect(wrapper.find('.modrinth-installed__error').exists()).toBe(false)
    expect(wrapper.findAll('.modrinth-row')).toHaveLength(5)

    wrapper.unmount()
  })

  it('hands the row and header actions up', async () => {
    const wrapper = mountInstalled({ mods: [makeInstalled('sodium')] })

    const row = wrapper.getComponent(ModrinthRow)
    row.vm.$emit('update')
    row.vm.$emit('uninstall')
    expect(wrapper.emitted('update')?.[0]).toEqual(['sodium'])
    expect(wrapper.emitted('uninstall')?.[0]).toEqual(['sodium'])

    await button(wrapper, 'Открыть папку модов')?.trigger('click')
    await button(wrapper, 'Проверить обновления')?.trigger('click')
    expect(wrapper.emitted('open-folder')).toHaveLength(1)
    expect(wrapper.emitted('check-updates')).toHaveLength(1)

    wrapper.unmount()
  })

  it('gates the modset buttons by the installed list and the export run', () => {
    const empty = mountInstalled()
    expect(button(empty, 'Сохранить набор')?.attributes('disabled')).toBeDefined()
    expect(button(empty, 'Импортировать набор')?.attributes('disabled')).toBeUndefined()

    const filled = mountInstalled({ mods: [makeInstalled('sodium')] })
    expect(button(filled, 'Сохранить набор')?.attributes('disabled')).toBeUndefined()
    expect(button(filled, 'Импортировать набор')?.attributes('disabled')).toBeUndefined()

    const exporting = mountInstalled({ mods: [makeInstalled('sodium')], isExporting: true })
    expect(button(exporting, 'Сохранить набор')?.attributes('aria-busy')).toBe('true')
    expect(button(exporting, 'Импортировать набор')?.attributes('disabled')).toBeDefined()

    empty.unmount()
    filled.unmount()
    exporting.unmount()
  })

  it('hands the modset actions up', async () => {
    const wrapper = mountInstalled({ mods: [makeInstalled('sodium')] })

    await button(wrapper, 'Сохранить набор')?.trigger('click')
    await button(wrapper, 'Импортировать набор')?.trigger('click')
    expect(wrapper.emitted('export-modset')).toHaveLength(1)
    expect(wrapper.emitted('import-modset')).toHaveLength(1)

    wrapper.unmount()
  })
})
