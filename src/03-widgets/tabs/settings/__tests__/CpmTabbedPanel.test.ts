import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import type { CpmTabbedPanelData } from '../cpmTabbedPanel'
import CpmTabbedPanel from '../CpmTabbedPanel.vue'

const colorsScss = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
const panelSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/settings/CpmTabbedPanel.vue'), 'utf-8')
const panelStyle = panelSource.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const compiledPanelStyle = (): string =>
  compileString(panelStyle.replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] }).css

const data: CpmTabbedPanelData = {
  tabs: ['Голова', 'Тело', 'Без группы'],
  'Голова': [
    { id: 'head-helmet', label: 'Шлем' },
    { id: 'head-glasses', label: 'Очки' },
    { id: 'head-locked', label: 'Служебный', disabled: true },
  ],
  'Тело': [
    { id: 'body-cape', label: 'Плащ' },
  ],
  'Без группы': [
    { id: 'misc-glow', label: 'Свечение' },
  ],
}

interface PanelOverrides {
  data?: CpmTabbedPanelData
  title?: string
  countPrefix?: string
  selectionLabel?: string
  emptyLabel?: string
  emptyDataLabel?: string
  showSelection?: boolean
}

const mountPanel = (
  modelValue: string[] = ['head-helmet'],
  overrides: PanelOverrides = {},
): VueWrapper => mount(CpmTabbedPanel, {
  props: {
    data,
    modelValue,
    title: 'Анимации',
    ...overrides,
  },
})

const filterButtons = (wrapper: VueWrapper): ReturnType<VueWrapper['findAll']> =>
  wrapper.findAll('.cpm-tabbed-panel__filters .segmented__item')

const filterButton = (wrapper: VueWrapper, label: string): ReturnType<VueWrapper['find']> | undefined =>
  filterButtons(wrapper).find((node) => node.text().trim().startsWith(label))

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

const item = (wrapper: VueWrapper, label: string): ReturnType<VueWrapper['find']> | undefined =>
  wrapper.findAll('.cpm-tabbed-panel__item').find((node) => node.text() === label)

describe('CpmTabbedPanel', () => {
  it('renders the title, counts, tabs and the first tab items', () => {
    const wrapper = mountPanel()

    expect(wrapper.find('.cpm-tabbed-panel__title').text()).toContain('Анимации')
    expect(wrapper.find('.cpm-tabbed-panel__count').text()).toBe('Выбрано: 1 из 5')
    const filters = filterButtons(wrapper)
    expect(filters.map((node) => normalizedText(node.text()))).toEqual([
      'Голова 1/3',
      'Тело 0/1',
      'Без группы 0/1',
    ])
    expect(filters.map((node) => node.find('.segmented__count').text())).toEqual([
      '1/3',
      '0/1',
      '0/1',
    ])
    expect(filters[0]?.attributes('aria-pressed')).toBe('true')
    expect(wrapper.findAll('.cpm-tabbed-panel__item').map((node) => node.text())).toEqual([
      'Шлем',
      'Очки',
      'Служебный',
    ])
  })

  it('uses the provided count prefix', () => {
    const wrapper = mountPanel([], { title: 'Слои', countPrefix: 'Показано' })

    expect(wrapper.find('.cpm-tabbed-panel__count').text()).toBe('Показано: 0 из 5')
  })

  it('switches the active tab', async () => {
    const wrapper = mountPanel()

    await filterButton(wrapper, 'Тело')?.trigger('click')

    expect(filterButton(wrapper, 'Тело')?.attributes('aria-pressed')).toBe('true')
    expect(wrapper.findAll('.cpm-tabbed-panel__item').map((node) => node.text())).toEqual([
      'Плащ',
    ])
  })

  it('appends a selected item and removes an already selected one', async () => {
    const wrapper = mountPanel()
    const glasses = item(wrapper, 'Очки')
    if (!glasses) throw new Error('Нет анимации «Очки»')
    await glasses.find('.checkbox__input').setValue(true)

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([
      ['head-helmet', 'head-glasses'],
    ])

    const removing = mountPanel(['head-helmet', 'head-glasses'])
    const helmet = item(removing, 'Шлем')
    if (!helmet) throw new Error('Нет анимации «Шлем»')
    await helmet.find('.checkbox__input').setValue(false)

    expect(removing.emitted('update:modelValue')?.[0]).toEqual([
      ['head-glasses'],
    ])
  })

  it('does not toggle disabled items', async () => {
    const wrapper = mountPanel(['head-locked'])
    const locked = item(wrapper, 'Служебный')
    if (!locked) throw new Error('Нет анимации «Служебный»')

    expect(locked.find('.checkbox__input').attributes('disabled')).toBeDefined()

    const chip = wrapper.find('.cpm-tabbed-panel__selected')
    expect(chip.find('.pill__close').attributes('disabled')).toBeDefined()
    await chip.trigger('click')

    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
  })

  it('shows the selected items in selection order and removes them from the tray', async () => {
    const wrapper = mountPanel(['body-cape', 'head-helmet'])

    const chips = wrapper.findAll('.cpm-tabbed-panel__selected')
    expect(chips.map((node) => node.find('.pill__label').text())).toEqual([
      'Плащ',
      'Шлем',
    ])

    await chips[0]?.find('.pill__close').trigger('click')

    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([
      ['head-helmet'],
    ])
  })

  it('labels the group filters and the selected-item buttons for screen readers', () => {
    const wrapper = mountPanel(['head-helmet'])

    expect(wrapper.find('[role="group"]').attributes('aria-label')).toBe('Анимации')
    expect(wrapper.find('.cpm-tabbed-panel__selected .pill__close').attributes('aria-label')).toBe('Закрыть Шлем')
  })

  it('hides the selection tray when requested', () => {
    const wrapper = mountPanel(['head-helmet'], { showSelection: false })

    expect(wrapper.find('.cpm-tabbed-panel__tray').exists()).toBe(false)
  })

  it('renders the actions slot in the header', () => {
    const wrapper = mount(CpmTabbedPanel, {
      props: { data, modelValue: [], title: 'Анимации' },
      slots: { actions: '<button class="test-action" type="button">Создать</button>' },
    })

    expect(wrapper.find('.cpm-tabbed-panel__actions .test-action').text()).toBe('Создать')
  })

  it('shows the empty data state without tabs', () => {
    const wrapper = mountPanel([], { data: { tabs: [] }, emptyDataLabel: 'В модели нет данных' })

    expect(filterButtons(wrapper)).toHaveLength(0)
    expect(wrapper.findAll('.cpm-tabbed-panel__item')).toHaveLength(0)
    expect(wrapper.find('.cpm-tabbed-panel__empty').text()).toBe('В модели нет данных')
    expect(wrapper.find('.cpm-tabbed-panel__tray').exists()).toBe(false)
  })

  it('opens the first remaining tab when the active one disappears', async () => {
    const wrapper = mountPanel()

    await wrapper.setProps({
      data: {
        tabs: ['Тело'],
        'Тело': [{ id: 'body-cape', label: 'Плащ' }],
      },
    })

    expect(wrapper.findAll('.cpm-tabbed-panel__item').map((node) => node.text())).toEqual([
      'Плащ',
    ])
  })

  it('takes the list column width from the asset token instead of a raw px value', () => {
    expect(colorsScss).toMatch(/--cpm-tabbed-panel-column-width:\s*150px;/)

    const css = compiledPanelStyle()
    expect(css).toMatch(/grid-template-columns:\s*repeat\(auto-fill,\s*minmax\(var\(--cpm-tabbed-panel-column-width\),\s*1fr\)\)/)
    expect(css).not.toMatch(/minmax\(150px/)
  })
})
