import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import GameSettings from '../GameSettings.vue'
import { DEFAULT_GAME_OPTIONS } from '@/04-features'
import {
  getGameOptions,
  importGlobalGameOptions,
  saveGameOptions,
  saveGlobalGameOptions,
} from '@/06-shared/api'
import {
  useCoreStore,
  useNotificationStore,
} from '@/05-entities'
import type { GameOptions, GameOptionsData } from '@/06-shared'
import { chatOptionFields, graphicsOptionFields, soundOptionFields } from '../game/options'
import { setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  getGameOptions: vi.fn(),
  importGlobalGameOptions: vi.fn(),
  saveGameOptions: vi.fn(),
  saveGlobalGameOptions: vi.fn(),
}))

const GROUPS = ['Графика', 'Звук', 'Чат', 'Ресурспаки']
const ALL_FIELDS = [...graphicsOptionFields, ...soundOptionFields, ...chatOptionFields]
const NOT_INSTALLED_TEXT =
  'Игра ещё не установлена: настройки запомнятся в лаунчере и впишутся в options.txt при установке'

const makeData = (options: Partial<GameOptions> = {}, data: Partial<GameOptionsData> = {}): GameOptionsData => ({
  options: { ...DEFAULT_GAME_OPTIONS, ...options },
  versionReady: true,
  availableResourcePacks: [],
  hasGlobal: false,
  ...data,
})

let page: VueWrapper | undefined

const mountPage = async (settle = true): Promise<VueWrapper> => {
  page = mount(GameSettings)
  if (settle) await flushPromises()
  else await nextTick()
  return page
}

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

const sectionByTitle = (wrapper: VueWrapper, title: string): DOMWrapper<Element> => {
  const section = wrapper
    .findAll('.settings-section')
    .find((item) => normalizedText(item.get('.settings-section__title').text()) === title)
  if (!section) throw new Error(`Карточка «${title}» не найдена`)
  return section
}

interface Queryable {
  findAll(selector: string): DOMWrapper<Element>[]
}

const buttonByText = (root: Queryable, label: string): DOMWrapper<HTMLButtonElement> => {
  const button = root.findAll('button').find((node) => normalizedText(node.text()) === label)
  if (!button) throw new Error(`Кнопка «${label}» не найдена`)
  return button as DOMWrapper<HTMLButtonElement>
}

const segmentButtons = (wrapper: VueWrapper): DOMWrapper<HTMLButtonElement>[] =>
  wrapper.findAll('button[aria-pressed]') as DOMWrapper<HTMLButtonElement>[]

const segmentButton = (wrapper: VueWrapper, label: string): DOMWrapper<HTMLButtonElement> => {
  const button = segmentButtons(wrapper).find((node) => normalizedText(node.text()) === label)
  if (!button) throw new Error(`Группа «${label}» не найдена в сегменте`)
  return button
}

const switchGroup = async (wrapper: VueWrapper, label: string): Promise<void> => {
  await segmentButton(wrapper, label).trigger('click')
}

const visibleTexts = (nodes: DOMWrapper<Element>[]): string[] =>
  nodes.filter((node) => node.isVisible()).map((node) => normalizedText(node.text()))

const sliderLabels = (root: VueWrapper | DOMWrapper<Element>): string[] =>
  visibleTexts(root.findAll('.game-slider-field__label'))

const dropdownLabels = (root: VueWrapper | DOMWrapper<Element>): string[] =>
  visibleTexts(root.findAll('.game-dropdown-field__text'))

const checkboxLabels = (root: VueWrapper | DOMWrapper<Element>): string[] =>
  visibleTexts(root.findAll('.game-checkbox-field .checkbox__label'))

const labelsOf = (fields: typeof ALL_FIELDS, kind: 'slider' | 'dropdown' | 'checkbox'): string[] =>
  fields.filter((field) => field.kind === kind).map((field) => field.label)

const firstRange = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> => {
  const input = wrapper.find('input[type="range"]')
  if (!input.exists()) throw new Error('Ползунок не найден')
  return input as DOMWrapper<HTMLInputElement>
}

const fieldCheckboxes = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement>[] =>
  wrapper.findAll('.game-checkbox-field input[type="checkbox"]') as DOMWrapper<HTMLInputElement>[]

const nodeByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const matches = wrapper.findAll('*').filter((node) => normalizedText(node.text()).includes(text))
  const node = matches[matches.length - 1]
  if (!node) throw new Error(`Элемент с текстом «${text}» не найден`)
  return node
}

beforeEach(() => {
  localStorage.clear()
  setActivePinia(createPinia())
  setProjectScope(useCoreStore(), 'proj')
  vi.spyOn(console, 'error').mockImplementation(() => {})
  vi.mocked(getGameOptions).mockReset().mockResolvedValue(makeData())
  vi.mocked(importGlobalGameOptions).mockReset().mockResolvedValue(null)
  vi.mocked(saveGameOptions).mockReset().mockResolvedValue(undefined)
  vi.mocked(saveGlobalGameOptions).mockReset().mockResolvedValue(undefined)
})

afterEach(() => {
  page?.unmount()
  page = undefined
  vi.restoreAllMocks()
})

describe('GameSettings', () => {
  it('opens with the Игра header, its actions and the four group segment on Графика', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { hasGlobal: true }))
    const wrapper = await mountPage()

    expect(wrapper.get('h2').text()).toBe('Игра')
    expect(normalizedText(wrapper.text())).toContain('Настройки options.txt профиля proj')

    const header = wrapper.get('.settings-page-header')
    expect(buttonByText(header, 'Сохранить глобально').exists()).toBe(true)
    expect(buttonByText(header, 'Импортировать общие').exists()).toBe(true)
    expect(header.findAll('button').map((node) => normalizedText(node.text()))).toEqual([
      'Сохранить глобально',
      'Импортировать общие',
    ])

    expect(segmentButtons(wrapper).map((node) => normalizedText(node.text()))).toEqual(GROUPS)
    expect(segmentButton(wrapper, 'Графика').attributes('aria-pressed')).toBe('true')
    expect(segmentButton(wrapper, 'Звук').attributes('aria-pressed')).toBe('false')
    expect(segmentButton(wrapper, 'Чат').attributes('aria-pressed')).toBe('false')
    expect(segmentButton(wrapper, 'Ресурспаки').attributes('aria-pressed')).toBe('false')
  })

  it('builds the subtitle from the current project', async () => {
    const wrapper = await mountPage()
    setProjectScope(useCoreStore(), 'Avelmor')
    await nextTick()

    expect(normalizedText(wrapper.text())).toContain('Настройки options.txt профиля Avelmor')
  })

  it('builds the Графика group from the five sliders, five dropdowns and the Экран card with four checkboxes', async () => {
    const wrapper = await mountPage()

    const graphics = sectionByTitle(wrapper, 'Графика')
    expect(sliderLabels(graphics)).toEqual(labelsOf(graphicsOptionFields, 'slider'))
    expect(dropdownLabels(graphics)).toEqual(labelsOf(graphicsOptionFields, 'dropdown'))
    expect(checkboxLabels(graphics)).toEqual([])

    const screen = sectionByTitle(wrapper, 'Экран')
    expect(checkboxLabels(screen)).toEqual(labelsOf(graphicsOptionFields, 'checkbox'))
    expect(sliderLabels(screen)).toEqual([])
    expect(dropdownLabels(screen)).toEqual([])
    expect(graphics.element.compareDocumentPosition(screen.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('builds the Звук group from the ten volume sliders in the soundOptionFields order', async () => {
    const wrapper = await mountPage()

    await switchGroup(wrapper, 'Звук')
    const sound = sectionByTitle(wrapper, 'Звук')

    expect(sliderLabels(sound)).toEqual(soundOptionFields.map((field) => field.label))
    expect(dropdownLabels(sound)).toEqual([])
    expect(checkboxLabels(sound)).toEqual([])
  })

  it('builds the Чат group from the visibility list, six sliders and three checkboxes', async () => {
    const wrapper = await mountPage()

    await switchGroup(wrapper, 'Чат')
    const chat = sectionByTitle(wrapper, 'Чат')

    expect(dropdownLabels(chat)).toEqual(labelsOf(chatOptionFields, 'dropdown'))
    expect(sliderLabels(chat)).toEqual(labelsOf(chatOptionFields, 'slider'))
    expect(checkboxLabels(chat)).toEqual(labelsOf(chatOptionFields, 'checkbox'))
  })

  it('shows a checkbox for every pack of the resourcepacks folder inside the Ресурспаки card', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(
      makeData({ resourcePacks: ['file/faithful.zip'] }, { availableResourcePacks: ['file/faithful.zip', 'file/barebones'] }),
    )
    const wrapper = await mountPage()

    await switchGroup(wrapper, 'Ресурспаки')
    const packs = sectionByTitle(wrapper, 'Ресурспаки')
    const labels = packs.findAll('.checkbox__label').map((node) => normalizedText(node.text()))

    expect(labels).toEqual(['faithful.zip', 'barebones'])
    const inputs = packs.findAll<HTMLInputElement>('input[type="checkbox"]')
    expect(inputs[0]?.element.checked).toBe(true)
    expect(inputs[1]?.element.checked).toBe(false)
  })

  it('switches groups in place without losing the edits of the other groups', async () => {
    const wrapper = await mountPage()

    await firstRange(wrapper).setValue('100')
    await switchGroup(wrapper, 'Звук')

    expect(segmentButton(wrapper, 'Звук').attributes('aria-pressed')).toBe('true')
    expect(segmentButton(wrapper, 'Графика').attributes('aria-pressed')).toBe('false')
    expect(sectionByTitle(wrapper, 'Звук').isVisible()).toBe(true)
    expect(sliderLabels(wrapper)).not.toContain('Угол обзора (FOV)')

    await switchGroup(wrapper, 'Графика')

    expect(firstRange(wrapper).element.value).toBe('100')
    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)
    expect(getGameOptions).toHaveBeenCalledTimes(1)
  })

  it('renders every options.txt field declared in options.ts across the four groups', async () => {
    const wrapper = await mountPage()
    const rendered: string[] = []

    for (const group of GROUPS) {
      await switchGroup(wrapper, group)
      rendered.push(...sliderLabels(wrapper), ...dropdownLabels(wrapper), ...checkboxLabels(wrapper))
    }

    const expected = ALL_FIELDS.map((field) => field.label)
    expect(rendered.slice().sort()).toEqual(expected.slice().sort())
    expect(new Set(rendered).size).toBe(rendered.length)
  })

  it('marks the form dirty on a slider edit and saves the whole field set', async () => {
    const wrapper = await mountPage()
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    await firstRange(wrapper).setValue('100')
    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)

    await wrapper.get('.settings-save-bar__btn').trigger('click')
    await flushPromises()

    const [call] = vi.mocked(saveGameOptions).mock.calls
    expect(call?.[0]).toBe('proj')
    expect(call?.[1]).toEqual(expect.objectContaining({ fov: 100 }))
    expect(Object.keys(call?.[1] ?? {}).sort()).toEqual(Object.keys(DEFAULT_GAME_OPTIONS).sort())
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
    expect(useNotificationStore().message).toBe('Настройки игры сохранены')
  })

  it('marks the form dirty on dropdown and checkbox edits and saves their values', async () => {
    const wrapper = await mountPage()

    await wrapper.get('.select-base__value').trigger('click')
    const [firstOption] = wrapper.findAll('.select-base-options__item')
    if (!firstOption) throw new Error('Опции списка не найдены')
    await firstOption.trigger('click')

    const [firstCheckbox] = fieldCheckboxes(wrapper)
    if (!firstCheckbox) throw new Error('Флажок не найден')
    await firstCheckbox.setValue(false)

    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)

    await wrapper.get('.settings-save-bar__btn').trigger('click')
    await flushPromises()

    expect(vi.mocked(saveGameOptions).mock.calls[0]?.[1]).toEqual(
      expect.objectContaining({ graphicsMode: 0, enableVsync: false }),
    )
  })

  it('saves globally with a busy button and the success notice', async () => {
    const wrapper = await mountPage()
    let releaseSave: () => void = () => {}
    vi.mocked(saveGlobalGameOptions).mockImplementationOnce(
      () => new Promise<void>((resolve) => { releaseSave = resolve }),
    )

    await buttonByText(wrapper.get('.settings-page-header'), 'Сохранить глобально').trigger('click')
    await flushPromises()

    expect(saveGlobalGameOptions).toHaveBeenCalledWith(expect.objectContaining({ fov: 70 }))
    const busyButton = buttonByText(wrapper.get('.settings-page-header'), 'Сохранить глобально')
    expect(busyButton.attributes('disabled')).toBeDefined()
    expect(busyButton.attributes('aria-busy')).toBe('true')

    releaseSave()
    await flushPromises()

    expect(buttonByText(wrapper.get('.settings-page-header'), 'Сохранить глобально').attributes('disabled')).toBeUndefined()
    expect(useNotificationStore().message).toBe('Настройки сохранены как общие')
  })

  it('hides the import action without global settings', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { hasGlobal: false }))
    const wrapper = await mountPage()

    expect(
      wrapper
        .get('.settings-page-header')
        .findAll('button')
        .some((node) => normalizedText(node.text()) === 'Импортировать общие'),
    ).toBe(false)
  })

  it('applies the imported global settings without saving them', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { hasGlobal: true }))
    vi.mocked(importGlobalGameOptions).mockResolvedValue({ ...DEFAULT_GAME_OPTIONS, fov: 75 })
    const wrapper = await mountPage()

    await buttonByText(wrapper.get('.settings-page-header'), 'Импортировать общие').trigger('click')
    await flushPromises()

    expect(importGlobalGameOptions).toHaveBeenCalled()
    expect(firstRange(wrapper).element.value).toBe('75')
    expect(useNotificationStore().message).toBe('Общие настройки подставлены, не забудьте сохранить')
    expect(saveGameOptions).not.toHaveBeenCalled()
  })

  it('notifies when there are no global settings to import and keeps the form', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { hasGlobal: true }))
    vi.mocked(importGlobalGameOptions).mockResolvedValue(null)
    const wrapper = await mountPage()

    await buttonByText(wrapper.get('.settings-page-header'), 'Импортировать общие').trigger('click')
    await flushPromises()

    expect(useNotificationStore().message).toBe('Общие настройки не найдены')
    expect(firstRange(wrapper).element.value).toBe('70')
  })

  it('shows the import error text', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { hasGlobal: true }))
    vi.mocked(importGlobalGameOptions).mockRejectedValue(new Error('server down'))
    const wrapper = await mountPage()

    await buttonByText(wrapper.get('.settings-page-header'), 'Импортировать общие').trigger('click')
    await flushPromises()

    expect(useNotificationStore().message).toBe('server down')
  })

  it('keeps the edited values and the dirty form when the save fails', async () => {
    vi.mocked(saveGameOptions).mockRejectedValueOnce(new Error('disk full'))
    const wrapper = await mountPage()

    await firstRange(wrapper).setValue('100')
    await wrapper.get('.settings-save-bar__btn').trigger('click')
    await flushPromises()

    expect(useNotificationStore().message).toBe('disk full')
    expect(firstRange(wrapper).element.value).toBe('100')
    expect(wrapper.find('.settings-save-bar').exists()).toBe(true)
  })

  it('shows the load error banner with retry and disables the save actions', async () => {
    vi.mocked(getGameOptions).mockRejectedValueOnce(new Error('options unreadable'))
    const wrapper = await mountPage()

    const error = wrapper.get('.load-error-row')
    expect(error.attributes('role')).toBe('alert')
    expect(normalizedText(error.text())).toContain('options unreadable')
    expect(buttonByText(wrapper.get('.settings-page-header'), 'Сохранить глобально').attributes('disabled')).toBeDefined()

    await error.get('button').trigger('click')
    await flushPromises()

    expect(vi.mocked(getGameOptions).mock.calls.length).toBeGreaterThanOrEqual(2)
    expect(wrapper.find('.load-error-row').exists()).toBe(false)
    expect(buttonByText(wrapper.get('.settings-page-header'), 'Сохранить глобально').attributes('disabled')).toBeUndefined()
  })

  it('shows skeletons hidden from the screen reader instead of the groups while loading', async () => {
    vi.mocked(getGameOptions).mockReturnValueOnce(new Promise<GameOptionsData>(() => {}))
    const wrapper = await mountPage(false)

    const skeletons = wrapper.findAll('.skeleton')
    expect(skeletons.length).toBeGreaterThan(0)
    skeletons.forEach((node) => expect(node.attributes('aria-hidden')).toBe('true'))
    expect(segmentButtons(wrapper).map((node) => normalizedText(node.text()))).toEqual(GROUPS)
    expect(wrapper.findAll('.settings-section__title').map((node) => normalizedText(node.text()))).toEqual([
      'Графика',
      'Экран',
    ])
    expect(wrapper.findAll('input[type="range"]').filter((node) => node.isVisible())).toHaveLength(0)
    expect(wrapper.findAll('input[type="checkbox"]').filter((node) => node.isVisible())).toHaveLength(0)
    expect(wrapper.findAll('.game-dropdown-field').filter((node) => node.isVisible())).toHaveLength(0)
  })

  it('shows the not-installed banner above the segment and keeps the fields editable', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { versionReady: false }))
    const wrapper = await mountPage()

    expect(normalizedText(wrapper.text())).toContain(NOT_INSTALLED_TEXT)
    const banner = nodeByText(wrapper, 'Игра ещё не установлена')
    expect(
      banner.element.compareDocumentPosition(segmentButton(wrapper, 'Графика').element) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy()

    expect(firstRange(wrapper).attributes('disabled')).toBeUndefined()
    expect(fieldCheckboxes(wrapper).every((node) => node.attributes('disabled') === undefined)).toBe(true)
  })

  it('keeps the global save and import actions in the header while the form is clean', async () => {
    vi.mocked(getGameOptions).mockResolvedValue(makeData({}, { hasGlobal: true }))
    const wrapper = await mountPage()

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
    expect(buttonByText(wrapper.get('.settings-page-header'), 'Сохранить глобально').exists()).toBe(true)
    expect(buttonByText(wrapper.get('.settings-page-header'), 'Импортировать общие').exists()).toBe(true)
  })
})
