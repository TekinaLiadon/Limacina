import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ModelTab from '../ModelTab.vue'
import SettingsSection from '../SettingsSection.vue'
import Viewer3D from '../Viewer3D.vue'
import { MODEL_TAB_LABELS, SUBTABS_ARIA_LABEL, EMPTY_STATES } from '../model-tab/copy'
import { useAccountsStore, useCoreStore, useNotificationStore, type CPMAnimation, type CPMChild, type CPMElement } from '@/05-entities'
import { listFiguraAvatars, listModels, readCpmProjectFile } from '@/06-shared/api'
import { parseCpmProjectFile } from '@/04-features/cpm-settings/cpmProjectParser'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

const webview = vi.hoisted(() => ({ onDragDropEvent: vi.fn() }))

vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: (): unknown => ({ onDragDropEvent: webview.onDragDropEvent }),
}))

vi.mock('@/06-shared/utils/reportError', () => ({ reportError: vi.fn() }))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  listModels: vi.fn().mockResolvedValue([]),
  listFiguraAvatars: vi.fn().mockResolvedValue([]),
  readCpmProjectFile: vi.fn(),
  savePlayerModel: vi.fn(),
  uploadModel: vi.fn(),
  deleteModel: vi.fn(),
}))

vi.mock('@/04-features/cpm-settings/cpmProjectParser', () => ({
  parseCpmProjectFile: vi.fn(),
}))

vi.mock('@/04-features/cpm-convert/bbmodelParser', () => ({
  parseBbmodel: vi.fn(),
}))

const CpmViewerStub = {
  name: 'CpmViewer',
  props: ['cpmData', 'activeLayers', 'activeAnimations', 'isAnimationPlaying', 'animationSpeed', 'isAnimationLooped'],
  template: '<div class="cpm-viewer__canvas" />',
}

const FiguraViewerStub = {
  name: 'FiguraViewer',
  template: '<div class="figura-viewer"><slot /></div>',
}

const formats: string[] = [
  MODEL_TAB_LABELS.cpm,
  MODEL_TAB_LABELS.blockbench,
  MODEL_TAB_LABELS.figura,
]

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

const isElementVisible = (element: Element): boolean => {
  let current: Element | null = element
  while (current !== null) {
    if (current instanceof HTMLElement) {
      if (current.style.display === 'none') return false
      if (current.hidden) return false
    }
    current = current.parentElement
  }
  return true
}

const visibleText = (wrapper: VueWrapper): string =>
  normalizedText(
    wrapper
      .findAll('*')
      .filter((node) => node.element.children.length === 0 && isElementVisible(node.element))
      .map((node) => node.text())
      .join(' '),
  )

const formatButtons = (wrapper: VueWrapper): DOMWrapper<Element>[] =>
  wrapper.findAll('button').filter((button) => formats.includes(normalizedText(button.text())))

const activeFormatLabel = (wrapper: VueWrapper): string =>
  normalizedText(
    formatButtons(wrapper).find((button) => button.attributes('aria-pressed') === 'true')?.text() ?? '',
  )

const formatGroupElement = (wrapper: VueWrapper): Element => {
  const [first] = formatButtons(wrapper)
  const group = first?.element.closest('[role="group"]')
  if (!group) throw new Error('Группа форматов не найдена')
  return group
}

const formatGroupLabel = (wrapper: VueWrapper, group: Element): string => {
  const ariaLabel = group.getAttribute('aria-label')
  if (ariaLabel) return normalizedText(ariaLabel)
  const labelledBy = group.getAttribute('aria-labelledby')
  if (!labelledBy) return ''
  const label = wrapper.find(`[id="${labelledBy}"]`)
  return label.exists() ? normalizedText(label.text()) : ''
}

const clickFormat = async (wrapper: VueWrapper, label: string): Promise<void> => {
  const button = formatButtons(wrapper).find((item) => normalizedText(item.text()) === label)
  if (button === undefined) throw new Error(`кнопка формата «${label}» не найдена`)
  await button.trigger('click')
}

const visiblePanels = (wrapper: VueWrapper): DOMWrapper<Element>[] =>
  wrapper.findAll('.model-tab__panel').filter((panel) => isElementVisible(panel.element))

const makeChild = (overrides: Partial<CPMChild> = {}): CPMChild => ({
  name: 'Рука',
  size: { x: 4, y: 12, z: 4 },
  offset: { x: 0, y: 0, z: 0 },
  pos: { x: 0, y: 0, z: 0 },
  rotation: { x: 0, y: 0, z: 0 },
  scale: { x: 1, y: 1, z: 1 },
  storeID: 7,
  ...overrides,
})

const makeElement = (children: CPMChild[]): CPMElement => ({
  id: 'root',
  name: 'Root',
  pos: { x: 0, y: 0, z: 0 },
  rotation: { x: 0, y: 0, z: 0 },
  children,
})

const makeProject = (animations: CPMAnimation[] = []) => ({
  config: {
    skinSize: { x: 64, y: 64 },
    skinType: 'default' as const,
    elements: [makeElement([makeChild()])],
  },
  textureBlob: new Blob(['png']),
  animations,
  animEnc: null,
})

const mountTab = (active = true): VueWrapper => mount(ModelTab, {
  props: { active },
  global: {
    stubs: { CpmViewer: CpmViewerStub, FiguraViewer: FiguraViewerStub },
  },
})

const loadCpmModel = async (wrapper: VueWrapper, path: string): Promise<void> => {
  vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
  vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
  useCoreStore().pendingCpmProjectPath = path
  await vi.waitFor((): void => {
    if (!wrapper.find('.cpm-viewer__canvas').exists()) throw new Error('модель не загружена')
  })
}

const buttonByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper.findAll('button').find((button) => normalizedText(button.text()) === text)

beforeEach((): void => {
  setActivePinia(createPinia())
  vi.spyOn(console, 'error').mockImplementation(() => {})
  URL.createObjectURL = vi.fn((): string => 'blob:cpm-texture')
  URL.revokeObjectURL = vi.fn()
  webview.onDragDropEvent.mockReset()
  webview.onDragDropEvent.mockImplementation(
    async (): Promise<() => void> => (): void => {},
  )
  vi.mocked(listModels).mockReset()
  vi.mocked(listModels).mockResolvedValue([])
  vi.mocked(listFiguraAvatars).mockReset()
  vi.mocked(listFiguraAvatars).mockResolvedValue([])
  vi.mocked(readCpmProjectFile).mockReset()
  vi.mocked(parseCpmProjectFile).mockReset()

  const core = useCoreStore()
  setProjectScope(core, 'proj')
  core.setProjectConfig(makeProjectConfig({ online: true }))
  useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
})

afterEach((): void => {
  vi.restoreAllMocks()
})

describe('ModelTab', () => {
  it('TC-1: renders the model card with the title, format label and format segment', () => {
    const wrapper = mountTab()
    const modelCard = wrapper
      .findAllComponents(SettingsSection)
      .find((section) => normalizedText(String(section.props('title') ?? '')) === 'Модель')

    expect(modelCard).toBeDefined()
    expect(wrapper.find('.settings-section__title').text()).toBe('Модель')
    expect(normalizedText(wrapper.text())).toContain('Формат модели')
    expect(formatGroupLabel(wrapper, formatGroupElement(wrapper))).toBe(SUBTABS_ARIA_LABEL)
    expect(formatButtons(wrapper).map((button) => normalizedText(button.text()))).toEqual(formats)
    expect(formatButtons(wrapper).map((button) => button.attributes('aria-pressed'))).toEqual([
      'true',
      'false',
      'false',
    ])
    expect(activeFormatLabel(wrapper)).toBe(MODEL_TAB_LABELS.cpm)
    expect(visiblePanels(wrapper)).toHaveLength(1)
    expect(visibleText(wrapper)).toContain(EMPTY_STATES.cpm)
  })

  it('does not mount hidden format viewers or load their lists while inactive', async () => {
    const wrapper = mountTab(false)
    await flushPromises()

    expect(wrapper.findAllComponents(Viewer3D)).toHaveLength(0)
    expect(vi.mocked(listModels)).not.toHaveBeenCalled()
    expect(vi.mocked(listFiguraAvatars)).not.toHaveBeenCalled()

    await wrapper.setProps({ active: true })
    await flushPromises()

    expect(wrapper.findAllComponents(Viewer3D).length).toBeGreaterThan(0)
    expect(vi.mocked(listModels)).toHaveBeenCalledTimes(1)
  })

  it('TC-1: keeps only the panel of the selected format under the segment', async () => {
    const wrapper = mountTab()

    expect(visibleText(wrapper)).toContain(EMPTY_STATES.cpm)
    expect(visibleText(wrapper)).not.toContain(EMPTY_STATES.blockbench)

    await clickFormat(wrapper, MODEL_TAB_LABELS.blockbench)

    expect(activeFormatLabel(wrapper)).toBe(MODEL_TAB_LABELS.blockbench)
    expect(formatButtons(wrapper).map((button) => button.attributes('aria-pressed'))).toEqual([
      'false',
      'true',
      'false',
    ])
    expect(visibleText(wrapper)).toContain(EMPTY_STATES.blockbench)
    expect(visibleText(wrapper)).not.toContain(EMPTY_STATES.cpm)
    expect(visibleText(wrapper)).not.toContain('Загрузить архив')
    expect(visiblePanels(wrapper)).toHaveLength(1)

    await clickFormat(wrapper, MODEL_TAB_LABELS.figura)

    expect(activeFormatLabel(wrapper)).toBe(MODEL_TAB_LABELS.figura)
    expect(visibleText(wrapper)).toContain('Загрузить архив')
    expect(visibleText(wrapper)).not.toContain(EMPTY_STATES.cpm)
    expect(visibleText(wrapper)).not.toContain(EMPTY_STATES.blockbench)
    expect(visiblePanels(wrapper)).toHaveLength(1)

    await clickFormat(wrapper, MODEL_TAB_LABELS.cpm)

    expect(visibleText(wrapper)).toContain(EMPTY_STATES.cpm)
    expect(visiblePanels(wrapper)).toHaveLength(1)
  })

  it('TC-1: gives every format its own panel content', async () => {
    const wrapper = mountTab()
    const texts: string[] = []

    for (const label of formats) {
      await clickFormat(wrapper, label)
      texts.push(visibleText(wrapper))
    }

    for (const text of texts) {
      expect(text.length).toBeGreaterThan(0)
    }
    expect(new Set(texts).size).toBe(formats.length)
  })

  it('TC-8: clears the loaded model and returns the load hint after reset confirmation', async () => {
    const wrapper = mountTab()
    await loadCpmModel(wrapper, '/models/hero.cpmproject')
    const notification = useNotificationStore()
    const reset = buttonByText(wrapper, 'Сбросить модель')
    if (reset === undefined) throw new Error('кнопка «Сбросить модель» не найдена')

    await reset.trigger('click')
    await vi.waitFor((): void => {
      if (!notification.popupVisible) throw new Error('подтверждение сброса не открылось')
    })
    notification.resolvePopup(true)
    await flushPromises()

    await vi.waitFor((): void => {
      if (wrapper.find('.cpm-viewer__canvas').exists()) throw new Error('модель не сброшена')
    })
    expect(visibleText(wrapper)).toContain(EMPTY_STATES.cpm)
  })

  it('TC-8: keeps the loaded cpm model when switching format panels', async () => {
    const wrapper = mountTab()
    await loadCpmModel(wrapper, '/models/hero.cpmproject')

    await clickFormat(wrapper, MODEL_TAB_LABELS.blockbench)
    await vi.waitFor((): void => {
      if (!visibleText(wrapper).includes(EMPTY_STATES.blockbench)) throw new Error('панель BlockBench не открыта')
    })

    await clickFormat(wrapper, MODEL_TAB_LABELS.cpm)
    await vi.waitFor((): void => {
      const canvas = wrapper.find('.cpm-viewer__canvas')
      if (!canvas.exists() || !isElementVisible(canvas.element)) throw new Error('модель не вернулась во вьювер')
    })
    expect(visibleText(wrapper)).not.toContain(EMPTY_STATES.cpm)
  })

  it('TC-15: uses the shared card and viewer and keeps the format segment in place', async () => {
    const wrapper = mountTab()
    const modelCard = wrapper
      .findAllComponents(SettingsSection)
      .find((section) => normalizedText(String(section.props('title') ?? '')) === 'Модель')

    expect(modelCard).toBeDefined()
    expect(wrapper.findComponent(Viewer3D).exists()).toBe(true)
    const group = formatGroupElement(wrapper)

    await clickFormat(wrapper, MODEL_TAB_LABELS.blockbench)
    await clickFormat(wrapper, MODEL_TAB_LABELS.figura)

    expect(formatGroupElement(wrapper)).toBe(group)
    expect(formatButtons(wrapper).map((button) => normalizedText(button.text()))).toEqual(formats)
    expect(visiblePanels(wrapper)).toHaveLength(1)
  })
})
