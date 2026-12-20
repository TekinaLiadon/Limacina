import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ModelTabCpm from '../model-tab/ModelTabCpm.vue'
import {
  useAccountsStore,
  useCoreStore,
  useNotificationStore,
  type CPMAnimation,
  type CPMChild,
  type CPMElement,
} from '@/05-entities'
import {
  copyToClipboard,
  fileSizeLimitMessage,
  selectFile,
  type UserContentItem,
} from '@/06-shared'
import { deleteModel, listModels, readCpmProjectFile, savePlayerModel, uploadModel } from '@/06-shared/api'
import { parseCpmProjectFile } from '@/04-features/cpm-settings/cpmProjectParser'
import { parseBbmodel } from '@/04-features/cpm-convert/bbmodelParser'
import { makeProjectConfig } from '@/test-support/fixtures'
import { EMPTY_STATES, FORMAT_HINTS, LIST_TITLES } from '../model-tab/copy'
import { setProjectScope } from '@/test-support/projectScope'

const MODEL_MAX_BYTES = 4 * 1024 * 1024

const webview = vi.hoisted(() => ({ onDragDropEvent: vi.fn() }))

vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: (): unknown => ({ onDragDropEvent: webview.onDragDropEvent }),
}))

vi.mock('@/06-shared/utils/reportError', () => ({ reportError: vi.fn() }))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  copyToClipboard: vi.fn(),
  selectFile: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  listModels: vi.fn().mockResolvedValue([]),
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
  emits: ['playing-changed', 'animation-finished', 'load-error'],
  template: '<div class="cpm-viewer__canvas" />',
}

interface DropEvent {
  payload: { type: 'enter' | 'leave'; paths?: string[] } | { type: 'drop'; paths: string[] }
}

interface DialogOptions {
  accept: string
  maxBytes: number
  readAs: string
  onError: (message: string) => void
  onLoad: (file: { name: string }, result: string | ArrayBuffer) => Promise<void>
}

interface ButtonScope {
  findAll(selector: string): DOMWrapper<Element>[]
}

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

const accessibleName = (element: Element): string => {
  const text = normalizedText(element.textContent ?? '')
  const aria = element.getAttribute('aria-label') ?? ''
  const title = element.getAttribute('title') ?? ''
  return `${text} ${aria} ${title}`.trim()
}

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

const makeGesture = (): CPMAnimation => ({
  id: 'wave',
  name: 'wave',
  kind: 'gesture',
  duration: 500,
  priority: 0,
  loop: true,
  additive: true,
  interpolator: 'linear_loop',
  hidden: false,
  frames: [],
  layerControlled: false,
})

const TINY_PNG_BYTES = [
  0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
  0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
  0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x40,
  0x08, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
]

const makeBbmodelResult = () => ({
  config: {
    skinSize: { x: 64, y: 64 },
    elements: [makeElement([makeChild()])],
  },
  skinPng: new Uint8Array(TINY_PNG_BYTES),
  animations: [makeGesture()],
})

const toArrayBuffer = (bytes: Uint8Array): ArrayBuffer => {
  const copy = new Uint8Array(bytes.byteLength)
  copy.set(bytes)
  return copy.buffer
}

const zippedBytes = (): Uint8Array => new Uint8Array([0x50, 0x4b, 0x03, 0x04, 0x00, 0x00])

const makeItem = (id: number, name: string, active: boolean): UserContentItem => ({
  id,
  url: `https://cdn.example.com/models/${name}`,
  active,
  format: 'cpm',
  createdAt: '2026-12-12T12:00:00',
})

let dropHandler: ((event: DropEvent) => void) | undefined

const mountPanel = (): VueWrapper =>
  mount(ModelTabCpm, { global: { stubs: { CpmViewer: CpmViewerStub } } })

const findButton = (scope: ButtonScope, label: string): DOMWrapper<Element> | undefined =>
  scope.findAll('button').find((item) => normalizedText(item.text()) === label)

const button = (scope: ButtonScope, label: string): DOMWrapper<Element> => {
  const found = findButton(scope, label)
  if (!found) throw new Error(`Кнопка «${label}» не найдена`)
  return found
}

const buttonsByPattern = (scope: ButtonScope, pattern: RegExp): DOMWrapper<Element>[] =>
  scope.findAll('button').filter((item) => pattern.test(accessibleName(item.element)))

const rowFor = (wrapper: VueWrapper, name: string, otherNames: string[]): DOMWrapper<Element> => {
  const matches = wrapper.findAll('div, li, article, section, tr').filter((element) => {
    const text = element.text()
    return text.includes(name) && otherNames.every((other) => !text.includes(other))
  })
  matches.sort((left, right) => (left.element.textContent ?? '').length - (right.element.textContent ?? '').length)
  const [row] = matches
  if (!row) throw new Error(`Строка «${name}» не найдена`)
  return row
}

const checkboxByLabel = (scope: ButtonScope, label: string): DOMWrapper<Element> => {
  const wrapper = scope.findAll('label').find((item) => normalizedText(item.text()) === label)
  if (!wrapper) throw new Error(`Флажок «${label}» не найден`)
  const input = wrapper.find('input[type="checkbox"]')
  if (!input.exists()) throw new Error(`Поле флажка «${label}» не найдено`)
  return input
}

const lastDialogOptions = (): DialogOptions => {
  const { calls } = vi.mocked(selectFile).mock
  const options = calls[calls.length - 1]?.[0] as DialogOptions | undefined
  if (options === undefined) throw new Error('диалог выбора файла не открывался')
  return options
}

const loadPendingModel = async (wrapper: VueWrapper, path: string): Promise<void> => {
  useCoreStore().pendingCpmProjectPath = path
  await vi.waitFor((): void => {
    if (!wrapper.find('.cpm-viewer__canvas').exists()) throw new Error('модель не загружена')
  })
}

const emitDrop = async (event: DropEvent): Promise<void> => {
  await vi.waitFor((): void => {
    if (dropHandler === undefined) throw new Error('слушатель дропа не зарегистрирован')
  })
  dropHandler?.(event)
  await flushPromises()
}

const dropPath = async (path: string): Promise<void> => {
  await emitDrop({ payload: { type: 'drop', paths: [path] } })
}

const waitForListTitle = async (wrapper: VueWrapper): Promise<void> => {
  await vi.waitFor((): void => {
    if (!wrapper.text().includes(LIST_TITLES.cpm)) throw new Error('заголовок списка не появился')
  })
}

beforeEach((): void => {
  setActivePinia(createPinia())
  vi.spyOn(console, 'error').mockImplementation(() => {})
  URL.createObjectURL = vi.fn((): string => 'blob:cpm-texture')
  URL.revokeObjectURL = vi.fn()
  dropHandler = undefined
  webview.onDragDropEvent.mockReset()
  webview.onDragDropEvent.mockImplementation(
    async (callback: (event: DropEvent) => void): Promise<() => void> => {
      dropHandler = callback
      return (): void => {}
    },
  )
  vi.mocked(listModels).mockReset()
  vi.mocked(listModels).mockResolvedValue([])
  vi.mocked(readCpmProjectFile).mockReset()
  vi.mocked(parseCpmProjectFile).mockReset()
  vi.mocked(parseBbmodel).mockReset()
  vi.mocked(savePlayerModel).mockReset()
  vi.mocked(savePlayerModel).mockResolvedValue(undefined)
  vi.mocked(uploadModel).mockReset()
  vi.mocked(uploadModel).mockResolvedValue({ id: 5, url: 'https://cdn.example.com/models/uploaded.cpmproject' })
  vi.mocked(deleteModel).mockReset()
  vi.mocked(deleteModel).mockResolvedValue(undefined)
  vi.mocked(copyToClipboard).mockReset()
  vi.mocked(copyToClipboard).mockResolvedValue(undefined)
  vi.mocked(selectFile).mockReset()

  const core = useCoreStore()
  setProjectScope(core, 'proj')
  core.setProjectConfig(makeProjectConfig({ online: true }))
  useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
})

afterEach((): void => {
  vi.restoreAllMocks()
})

describe('ModelTabCpm empty state', () => {
  it('TC-12: shows the cpm empty label instead of the viewer', async () => {
    const wrapper = mountPanel()
    await flushPromises()

    expect(wrapper.find('.model-tab__viewer-empty').text()).toBe(EMPTY_STATES.cpm)
    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(false)
  })

  it('TC-12: names the viewer as a model preview and leaves the keyboard alone', async () => {
    const wrapper = mountPanel()
    await flushPromises()

    const viewer = wrapper
      .findAll('[role="group"], [role="img"], [role="region"], [aria-label]')
      .find((node) => {
        const label = accessibleName(node.element)
        return /Просмотр.*модели/i.test(label) && node.attributes('role') !== 'dialog'
      })
    expect(viewer).toBeDefined()
    const event = new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true, cancelable: true })
    viewer?.element.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(false)
  })

  it('TC-2: renders the cpm panel with viewer, drag hint, actions, format line and model list', async () => {
    vi.mocked(listModels).mockResolvedValue([
      makeItem(1, 'steve-fancy.cpmproject', true),
    ])
    const wrapper = mountPanel()
    await waitForListTitle(wrapper)

    expect(wrapper.find('.model-tab__panel').exists()).toBe(true)
    expect(wrapper.find('.viewer-3d').exists()).toBe(true)
    expect(wrapper.text()).toContain('Перетащите файл модели в просмотр или загрузите кнопкой')
    expect(findButton(wrapper, 'Загрузить модель')).toBeDefined()
    expect(findButton(wrapper, 'Отправить')).toBeUndefined()
    expect(findButton(wrapper, 'Сбросить модель')).toBeUndefined()
    expect(wrapper.text()).toContain(FORMAT_HINTS.cpm(MODEL_MAX_BYTES))
    expect(wrapper.text()).toContain(LIST_TITLES.cpm)
    expect(rowFor(wrapper, 'steve-fancy.cpmproject', [])).toBeDefined()
  })

  it('renders the empty viewer without zoom and tool panels', async () => {
    const wrapper = mountPanel()
    await flushPromises()

    expect(wrapper.find('.viewer-3d').classes()).toContain('viewer-3d--empty')
    expect(wrapper.find('.viewer-3d__pill').exists()).toBe(false)
    expect(wrapper.find('.viewer-3d__panel').exists()).toBe(false)
  })

  it('hides the layers and animations panels without a model', async () => {
    const wrapper = mountPanel()
    await flushPromises()

    expect(wrapper.text()).not.toContain('Показать пустые слои')
    expect(wrapper.find('.cpm-animation-panel').exists()).toBe(false)
  })
})

describe('ModelTabCpm list states', () => {
  it('TC-4: shows loading placeholders hidden from the screen reader', async () => {
    vi.mocked(listModels).mockReturnValue(new Promise<UserContentItem[]>(() => {}))
    const wrapper = mountPanel()
    await flushPromises()

    expect(wrapper.text()).toContain(LIST_TITLES.cpm)
    const skeletons = wrapper.findAll('.skeleton')
    expect(skeletons.length).toBeGreaterThan(0)
    for (const skeleton of skeletons) {
      const hidden = skeleton.attributes('aria-hidden') === 'true'
        || skeleton.element.closest('[aria-hidden="true"]') !== null
      expect(hidden).toBe(true)
    }
  })

  it('TC-4: shows the empty list text and the first-model hint without an error', async () => {
    const wrapper = mountPanel()
    await vi.waitFor((): void => {
      if (!/(?:загруженных\s+)?модел\p{L}*\s+пока\s+нет/iu.test(wrapper.text())) {
        throw new Error('пустой список не показал текст')
      }
    })

    expect(wrapper.text()).toMatch(/(?:загруженных\s+)?модел\p{L}*\s+пока\s+нет/iu)
    expect(wrapper.text()).toMatch(/загрузите\s+перв\p{L}*\s+модель/iu)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    expect(wrapper.find('.viewer-3d').exists()).toBe(true)
  })

  it('TC-4: shows the list error with a retry that reloads the list', async () => {
    vi.mocked(listModels)
      .mockRejectedValueOnce(new Error('нет сети'))
      .mockResolvedValueOnce([makeItem(2, 'two.cpmproject', true)])
    const wrapper = mountPanel()

    await vi.waitFor((): void => {
      if (!wrapper.find('[role="alert"]').exists()) throw new Error('ошибка списка не показана')
    })
    const alert = wrapper.find('[role="alert"]')
    expect(alert.text()).toContain('Не удалось загрузить список моделей')
    expect(normalizedText(alert.text())).toContain('Повторить')

    await button(alert, 'Повторить').trigger('click')
    await vi.waitFor((): void => {
      if (!wrapper.text().includes('two.cpmproject')) throw new Error('список не перезагружен')
    })
    expect(vi.mocked(listModels)).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  })
})

describe('ModelTabCpm loaded model', () => {
  it('TC-2: shows the viewer, the layers card and every action', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()

    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(true)
    expect(wrapper.find('.model-tab__viewer-empty').exists()).toBe(false)
    expect(wrapper.text()).toContain('Показать пустые слои')
    expect(findButton(wrapper, 'Заменить модель')).toBeDefined()
    expect(findButton(wrapper, 'Отправить')).toBeDefined()
    expect(findButton(wrapper, 'Сбросить модель')).toBeDefined()
  })

  it('TC-5: loads a cpmproject into the viewer and shows its name', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()

    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(true)
    expect(wrapper.find('.model-tab__viewer-empty').exists()).toBe(false)
    expect(wrapper.text()).toContain('hero')
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  })

  it('TC-5: loads a bbmodel chosen through the dialog into the viewer', async () => {
    vi.mocked(parseBbmodel).mockReturnValue(makeBbmodelResult())
    const wrapper = mountPanel()
    await flushPromises()

    await button(wrapper, 'Загрузить модель').trigger('click')
    const options = lastDialogOptions()
    expect(options.accept).toContain('.cpmproject')
    expect(options.accept).toContain('.bbmodel')
    expect(options.maxBytes).toBe(MODEL_MAX_BYTES)
    expect(options.readAs).toBe('arrayBuffer')
    await options.onLoad({ name: 'hero.bbmodel' }, toArrayBuffer(zippedBytes()))
    await flushPromises()

    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(true)
    expect(wrapper.text()).toContain('hero')
  })

  it('TC-13: reports a model read error next to the viewer and keeps the list', async () => {
    vi.mocked(listModels).mockResolvedValue([makeItem(1, 'kept.cpmproject', true)])
    vi.mocked(readCpmProjectFile).mockRejectedValue(new Error('Не удалось прочитать файл модели'))
    const wrapper = mountPanel()
    await waitForListTitle(wrapper)

    useCoreStore().pendingCpmProjectPath = '/models/broken.cpmproject'
    await vi.waitFor((): void => {
      if (!wrapper.find('[role="alert"]').exists()) throw new Error('ошибка загрузки не показана')
    })

    expect(wrapper.find('[role="alert"]').text()).toContain('Не удалось прочитать файл модели')
    expect(rowFor(wrapper, 'kept.cpmproject', [])).toBeDefined()
  })

  it('TC-13: reports a texture error next to the viewer and keeps the list', async () => {
    vi.mocked(listModels).mockResolvedValue([makeItem(1, 'kept.cpmproject', true)])
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()
    await waitForListTitle(wrapper)
    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    wrapper.findComponent({ name: 'CpmViewer' }).vm.$emit('load-error')
    await flushPromises()

    expect(wrapper.find('[role="alert"]').text()).toContain('Не удалось загрузить текстуру модели')
    expect(rowFor(wrapper, 'kept.cpmproject', [])).toBeDefined()
  })

  it('keeps the animation panel off for a model without animations', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()

    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    expect(wrapper.find('.cpm-animation-panel').exists()).toBe(false)
  })

  it('TC-9: renders animations and layers in a separate card outside the viewer', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject([makeGesture()]))
    const wrapper = mountPanel()

    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    const cards = wrapper
      .findAll('.settings-section')
      .filter((card) => normalizedText(card.find('.settings-section__title').text()) === 'Анимации и слои')
    expect(cards).toHaveLength(1)
    const card = cards[0]!
    expect(card.find('.viewer-3d').exists()).toBe(false)
    expect(wrapper.find('.viewer-3d').element.contains(card.element)).toBe(false)
    expect(card.text()).toContain('wave')
    expect(card.text()).toContain('Показать пустые слои')
  })

  it('TC-9: selecting an animation starts it, playback toggles and layers hide and show parts', async () => {
    const project = makeProject([makeGesture()])
    project.config.elements = [
      makeElement([
        makeChild(),
        makeChild({ name: 'Пусто', storeID: 8, size: { x: 0, y: 0, z: 0 } }),
      ]),
    ]
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(project)
    const wrapper = mountPanel()
    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    const cards = wrapper
      .findAll('.settings-section')
      .filter((card) => normalizedText(card.find('.settings-section__title').text()) === 'Анимации и слои')
    if (cards.length === 0) throw new Error('карточка анимаций и слоёв не найдена')
    const card = cards[0]!
    const viewer = wrapper.findComponent({ name: 'CpmViewer' })

    await checkboxByLabel(card, 'wave').setValue(true)
    await vi.waitFor((): void => {
      const active = viewer.props('activeAnimations') as unknown[]
      if (active.length !== 1) throw new Error('анимация не выбрана')
    })
    expect(card.text()).not.toContain('Пусто')

    await buttonsByPattern(card, /воспроизвести/i)[0]!.trigger('click')
    expect(viewer.props('isAnimationPlaying')).toBe(true)

    await checkboxByLabel(card, 'Рука').setValue(false)
    await vi.waitFor((): void => {
      const layers = viewer.props('activeLayers') as number[]
      if (layers.includes(7)) throw new Error('слой не скрыт')
    })
    await checkboxByLabel(card, 'Рука').setValue(true)
    await vi.waitFor((): void => {
      const layers = viewer.props('activeLayers') as number[]
      if (!layers.includes(7)) throw new Error('слой не показан')
    })

    await checkboxByLabel(card, 'Показать пустые слои').setValue(true)
    await vi.waitFor((): void => {
      if (!card.text().includes('Пусто')) throw new Error('пустой слой не показан')
    })
  })

  it('TC-7: offline profile saves the model into the game instead of uploading', async () => {
    useCoreStore().setProjectConfig(makeProjectConfig({ online: false }))
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseBbmodel).mockReturnValue(makeBbmodelResult())
    const wrapper = mountPanel()
    await loadPendingModel(wrapper, '/models/hero.bbmodel')

    expect(findButton(wrapper, 'Сохранить в игру')).toBeDefined()
    expect(findButton(wrapper, 'Отправить')).toBeUndefined()
    expect(wrapper.text()).toContain('Локальный профиль')

    await button(wrapper, 'Сохранить в игру').trigger('click')
    await vi.waitFor((): void => {
      expect(savePlayerModel).toHaveBeenCalledWith(
        'proj',
        expect.objectContaining({ name: 'hero', format: 'cpm', url: null }),
      )
    })
    expect(useNotificationStore().message).toBe('Модель сохранена в игру')
    expect(vi.mocked(uploadModel)).not.toHaveBeenCalled()
  })

  it('TC-7: server profile uploads the model through Отправить', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseBbmodel).mockReturnValue(makeBbmodelResult())
    const wrapper = mountPanel()
    await loadPendingModel(wrapper, '/models/hero.bbmodel')

    expect(findButton(wrapper, 'Отправить')).toBeDefined()
    expect(findButton(wrapper, 'Сохранить в игру')).toBeUndefined()

    await button(wrapper, 'Отправить').trigger('click')
    await vi.waitFor((): void => {
      expect(uploadModel).toHaveBeenCalledTimes(1)
    })
    expect(vi.mocked(uploadModel).mock.calls[0]?.[0]).toEqual(expect.any(String))
    await vi.waitFor((): void => {
      expect(savePlayerModel).toHaveBeenCalledWith(
        'proj',
        expect.objectContaining({
          name: 'hero',
          url: 'https://cdn.example.com/models/uploaded.cpmproject',
          modelId: 5,
          format: 'cpm',
        }),
      )
    })
  })

  it('shows the offline save action instead of the server action in an offline project', async () => {
    useCoreStore().setProjectConfig(makeProjectConfig({ online: false }))
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()

    await loadPendingModel(wrapper, '/models/hero.cpmproject')

    expect(findButton(wrapper, 'Сохранить в игру')).toBeDefined()
    expect(findButton(wrapper, 'Отправить')).toBeUndefined()
    expect(wrapper.text()).toContain('Локальный профиль')
  })
})

describe('ModelTabCpm model list', () => {
  it('keeps only cpm entries in the list', async () => {
    vi.mocked(listModels).mockResolvedValue([
      { id: 1, url: 'https://cdn/one.cpm' },
      { id: 2, url: 'https://cdn/two.cpm', format: 'cpm' },
      { id: 3, url: 'https://cdn/three.bbmodel', format: 'bbmodel' },
    ])
    const wrapper = mountPanel()

    await waitForListTitle(wrapper)
    await vi.waitFor((): void => {
      if (!wrapper.text().includes('two.cpm')) throw new Error('список не отфильтрован')
    })

    expect(wrapper.text()).toContain('one.cpm')
    expect(wrapper.text()).toContain('two.cpm')
    expect(wrapper.text()).not.toContain('three.bbmodel')
    expect(wrapper.text()).toContain(LIST_TITLES.cpm)
  })

  it('TC-3: shows the name, Выбрана label and row actions and wires copy and delete', async () => {
    const first = makeItem(1, 'steve-fancy.cpmproject', true)
    const second = makeItem(2, 'alex-casual.cpmproject', false)
    vi.mocked(listModels)
      .mockResolvedValueOnce([first, second])
      .mockResolvedValueOnce([first])
    const wrapper = mountPanel()
    await vi.waitFor((): void => {
      if (!wrapper.text().includes('alex-casual.cpmproject')) throw new Error('строки не загрузились')
    })

    const activeRow = rowFor(wrapper, 'steve-fancy.cpmproject', ['alex-casual.cpmproject'])
    const inactiveRow = rowFor(wrapper, 'alex-casual.cpmproject', ['steve-fancy.cpmproject'])
    expect(activeRow.text()).toContain('Выбрана')
    expect(activeRow.text()).toContain('12 декабря 2026')
    expect(activeRow.text()).not.toContain('https://')
    expect(findButton(activeRow, 'Активировать')).toBeUndefined()
    expect(inactiveRow.text()).toContain('Активировать')
    expect(inactiveRow.text()).not.toContain('https://')
    expect(findButton(inactiveRow, 'Активировать')).toBeDefined()
    expect(buttonsByPattern(inactiveRow, /копир/i)).toHaveLength(1)
    expect(buttonsByPattern(inactiveRow, /удал/i)).toHaveLength(1)

    await buttonsByPattern(inactiveRow, /копир/i)[0]!.trigger('click')
    await vi.waitFor((): void => {
      expect(copyToClipboard).toHaveBeenCalledWith(second.url)
    })

    await buttonsByPattern(inactiveRow, /удал/i)[0]!.trigger('click')
    const notification = useNotificationStore()
    await vi.waitFor((): void => {
      if (!notification.popupVisible) throw new Error('подтверждение удаления не открылось')
    })
    notification.resolvePopup(true)
    await flushPromises()
    await vi.waitFor((): void => {
      if (!vi.mocked(deleteModel).mock.calls.some((call) => call[0] === 2)) throw new Error('удаление не вызвано')
    })
    expect(vi.mocked(deleteModel)).toHaveBeenCalledWith(2)
    await vi.waitFor((): void => {
      if (wrapper.text().includes('alex-casual.cpmproject')) throw new Error('строка не удалена')
    })
    expect(vi.mocked(listModels)).toHaveBeenCalledTimes(2)
  })

  it('TC-3: activates an inactive model through savePlayerModel and reloads the list', async () => {
    const active = makeItem(1, 'steve-fancy.cpmproject', true)
    const inactive = makeItem(2, 'alex-casual.cpmproject', false)
    vi.mocked(listModels)
      .mockResolvedValueOnce([active, inactive])
      .mockResolvedValueOnce([
        { ...active, active: false },
        { ...inactive, active: true },
      ])
    vi.mocked(savePlayerModel).mockResolvedValue(undefined)
    const wrapper = mountPanel()
    await vi.waitFor((): void => {
      if (!wrapper.text().includes('alex-casual.cpmproject')) throw new Error('строки не загрузились')
    })

    const inactiveRow = rowFor(wrapper, 'alex-casual.cpmproject', ['steve-fancy.cpmproject'])
    await button(inactiveRow, 'Активировать').trigger('click')
    await vi.waitFor((): void => {
      if (!vi.mocked(savePlayerModel).mock.calls.length) throw new Error('активация не вызвана')
    })

    expect(vi.mocked(savePlayerModel)).toHaveBeenCalledWith(
      'proj',
      expect.objectContaining({
        name: 'alex-casual',
        url: inactive.url,
        modelId: 2,
        format: 'cpm',
        slim: false,
        data: null,
      }),
    )
    await vi.waitFor((): void => {
      if (vi.mocked(listModels).mock.calls.length < 2) throw new Error('список не перезагружен')
    })
    await vi.waitFor((): void => {
      const activeRow = rowFor(wrapper, 'alex-casual.cpmproject', ['steve-fancy.cpmproject'])
      if (!activeRow.text().includes('Выбрана')) throw new Error('строка не стала выбранной')
    })
  })
})

describe('ModelTabCpm validation and drop', () => {
  it('TC-5: rejects a png drop with the accepted format message and keeps the loaded model', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()
    await loadPendingModel(wrapper, '/models/hero.cpmproject')
    vi.mocked(readCpmProjectFile).mockClear()

    await dropPath('/models/skin.png')

    expect(wrapper.find('[role="alert"]').text()).toBe('Допустимый формат: .cpmproject, .bbmodel')
    expect(readCpmProjectFile).not.toHaveBeenCalled()
    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(true)
    expect(findButton(wrapper, 'Отправить')).toBeDefined()
  })

  it('TC-5: rejects an oversized model with the previous size message and keeps the loaded model', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()
    await loadPendingModel(wrapper, '/models/hero.cpmproject')
    vi.mocked(parseCpmProjectFile).mockClear()
    const oversized = MODEL_MAX_BYTES + 1
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(oversized))

    await dropPath('/models/huge.cpmproject')

    expect(wrapper.find('[role="alert"]').text()).toBe(fileSizeLimitMessage(MODEL_MAX_BYTES, oversized))
    expect(parseCpmProjectFile).not.toHaveBeenCalled()
    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(true)
  })

  it('TC-6: shows the drop hint over the viewer and accepts files by the same rules', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()
    await flushPromises()

    await emitDrop({ payload: { type: 'enter', paths: ['/models/hero.cpmproject'] } })
    expect(wrapper.text()).toContain('Отпустите файл')
    await emitDrop({ payload: { type: 'leave' } })
    expect(wrapper.text()).not.toContain('Отпустите файл')

    await dropPath('/models/hero.cpmproject')
    await vi.waitFor((): void => {
      if (!wrapper.find('.cpm-viewer__canvas').exists()) throw new Error('модель не загружена')
    })
    expect(parseCpmProjectFile).toHaveBeenCalledWith(new Uint8Array(8))
  })

  it('TC-6: loads the model from a bbmodel drop', async () => {
    vi.mocked(readCpmProjectFile).mockResolvedValue(new Uint8Array(8))
    vi.mocked(parseBbmodel).mockReturnValue(makeBbmodelResult())
    const wrapper = mountPanel()
    await flushPromises()

    await dropPath('/models/hero.bbmodel')

    await vi.waitFor((): void => {
      if (!wrapper.find('.cpm-viewer__canvas').exists()) throw new Error('модель не загружена')
    })

    expect(readCpmProjectFile).toHaveBeenCalledWith('/models/hero.bbmodel')
    expect(parseBbmodel).toHaveBeenCalledWith(new Uint8Array(8))
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    expect(findButton(wrapper, 'Отправить')).toBeDefined()
  })

  it('TC-5: accepts the cpm project file through the file dialog', async () => {
    vi.mocked(parseCpmProjectFile).mockResolvedValue(makeProject())
    const wrapper = mountPanel()
    await flushPromises()

    await button(wrapper, 'Загрузить модель').trigger('click')
    const options = lastDialogOptions()
    await options.onLoad({ name: 'hero.cpmproject' }, toArrayBuffer(zippedBytes()))
    await flushPromises()

    expect(wrapper.find('.cpm-viewer__canvas').exists()).toBe(true)
    expect(wrapper.text()).toContain('hero')
  })
})
