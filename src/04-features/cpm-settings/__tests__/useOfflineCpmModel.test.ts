import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref, shallowRef, type Ref } from 'vue'
import { flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { savePlayerModel } from '@/06-shared/api'
import { useCoreStore, useNotificationStore, type CPMData } from '@/05-entities'
import { useOfflineCpmModel } from '../useOfflineCpmModel'
import { withSetup } from '@/test-support/withSetup'
import { setProjectScope } from '@/test-support/projectScope'

const exporter = vi.hoisted(() => ({
  cpmProjectToBytes: vi.fn(),
  cpmConfigToBytes: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  savePlayerModel: vi.fn(),
}))

vi.mock('@/04-features/cpm-convert/cpmProjectExporter', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/04-features/cpm-convert/cpmProjectExporter')>()),
  cpmProjectToBytes: exporter.cpmProjectToBytes,
  cpmConfigToBytes: exporter.cpmConfigToBytes,
}))

const makeCpmData = (skinType: 'default' | 'slim'): CPMData => ({
  config: {
    skinSize: { x: 64, y: 64 },
    skinType,
    elements: [],
  },
  textureUrl: 'blob:mock-texture',
  animations: [],
  animEnc: null,
})

describe('useOfflineCpmModel', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(savePlayerModel).mockReset()
    exporter.cpmProjectToBytes.mockReset()
    exporter.cpmConfigToBytes.mockReset()
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  const setupOffline = (
    bytes: Uint8Array | null,
    cpmData: CPMData | null,
    skinPng: Uint8Array | null = null,
    format?: 'cpm' | 'bbmodel',
  ): { offline: ReturnType<typeof useOfflineCpmModel>; errorMessage: Ref<string> } => {
    const { result } = withSetup(() => {
      const errorMessage = ref('')
      const offline = useOfflineCpmModel({
        cpmFileBytes: ref(bytes),
        cpmData: shallowRef(cpmData),
        cpmSkinPng: ref(skinPng),
        modelName: computed((): string => 'hero'),
        errorMessage,
        ...(format === undefined ? {} : { format }),
      })
      return { offline, errorMessage }
    })
    return result
  }

  it('saves the model into the game as raw bytes', async () => {
    vi.mocked(savePlayerModel).mockResolvedValue(undefined)
    exporter.cpmProjectToBytes.mockResolvedValue(new Uint8Array([1, 2, 3]))
    setProjectScope(useCoreStore(), 'proj')
    const { offline } = setupOffline(new Uint8Array(8), makeCpmData('default'))

    await offline.handleSaveModelOffline()

    expect(exporter.cpmProjectToBytes).toHaveBeenCalledWith(new Uint8Array(8), makeCpmData('default'))
    expect(exporter.cpmConfigToBytes).not.toHaveBeenCalled()
    expect(savePlayerModel).toHaveBeenCalledWith('proj', {
      name: 'hero',
      url: null,
      modelId: null,
      slim: false,
      format: 'cpm',
      data: new Uint8Array([1, 2, 3]),
    })
    const [, payload] = vi.mocked(savePlayerModel).mock.calls[0]!
    expect(payload.data).toBeInstanceOf(Uint8Array)
    expect(useNotificationStore().message).toBe('Модель сохранена в игру')
    expect(offline.isSaving.value).toBe(false)
  })

  it('saves a bbmodel model through the config exporter', async () => {
    vi.mocked(savePlayerModel).mockResolvedValue(undefined)
    exporter.cpmConfigToBytes.mockReturnValue(new Uint8Array([5, 6]))
    setProjectScope(useCoreStore(), 'proj')
    const data = makeCpmData('default')
    const { offline } = setupOffline(new Uint8Array(8), data, new Uint8Array([1, 2, 3]))

    await offline.handleSaveModelOffline()

    expect(exporter.cpmConfigToBytes).toHaveBeenCalledWith(
      data.config,
      new Uint8Array([1, 2, 3]),
      { animations: [] },
    )
    expect(exporter.cpmProjectToBytes).not.toHaveBeenCalled()
    expect(savePlayerModel).toHaveBeenCalledWith('proj', expect.objectContaining({ data: new Uint8Array([5, 6]) }))
    expect(useNotificationStore().message).toBe('Модель сохранена в игру')
    expect(offline.isSaving.value).toBe(false)
  })

  it('passes the slim flag from the opened model', async () => {
    vi.mocked(savePlayerModel).mockResolvedValue(undefined)
    exporter.cpmProjectToBytes.mockResolvedValue(new Uint8Array([1]))
    setProjectScope(useCoreStore(), 'proj')
    const { offline } = setupOffline(new Uint8Array(4), makeCpmData('slim'))

    await offline.handleSaveModelOffline()

    expect(savePlayerModel).toHaveBeenCalledWith('proj', expect.objectContaining({ slim: true }))
  })

  it('passes the bbmodel format from the composable option', async () => {
    vi.mocked(savePlayerModel).mockResolvedValue(undefined)
    exporter.cpmProjectToBytes.mockResolvedValue(new Uint8Array([1]))
    setProjectScope(useCoreStore(), 'proj')
    const { offline } = setupOffline(new Uint8Array(4), makeCpmData('default'), null, 'bbmodel')

    await offline.handleSaveModelOffline()

    expect(savePlayerModel).toHaveBeenCalledWith('proj', expect.objectContaining({ format: 'bbmodel' }))
  })

  it('surfaces the offline save failure', async () => {
    exporter.cpmProjectToBytes.mockRejectedValue(new Error('bad archive'))
    const { offline, errorMessage } = setupOffline(new Uint8Array(8), makeCpmData('default'))

    await offline.handleSaveModelOffline()

    expect(errorMessage.value).toBe('bad archive')
    expect(useNotificationStore().message).not.toBe('Модель сохранена в игру')
    expect(offline.isSaving.value).toBe(false)
  })

  it('skips the save without an opened model', async () => {
    const { offline } = setupOffline(null, null)

    await offline.handleSaveModelOffline()

    expect(savePlayerModel).not.toHaveBeenCalled()
    expect(exporter.cpmProjectToBytes).not.toHaveBeenCalled()
  })

  it('writes to the captured project when it switches before the save is issued', async () => {
    vi.mocked(savePlayerModel).mockResolvedValue(undefined)
    let releaseBytes: (bytes: Uint8Array) => void = () => {}
    exporter.cpmProjectToBytes.mockImplementationOnce(
      () =>
        new Promise<Uint8Array>((resolve) => {
          releaseBytes = resolve
        }),
    )
    const { offline } = setupOffline(new Uint8Array(8), makeCpmData('default'))
    setProjectScope(useCoreStore(), 'proj')

    const saving = offline.handleSaveModelOffline()
    await flushPromises()
    setProjectScope(useCoreStore(), 'other')
    releaseBytes(new Uint8Array([1, 2, 3]))
    await saving

    expect(savePlayerModel).toHaveBeenCalledWith('proj', expect.objectContaining({ data: new Uint8Array([1, 2, 3]) }))
    expect(useNotificationStore().message).not.toBe('Модель сохранена в игру')
    expect(offline.isSaving.value).toBe(false)
  })

  it('skips the success notification when the project switches mid-save', async () => {
    let releaseSave: () => void = () => {}
    vi.mocked(savePlayerModel).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseSave = resolve
        }),
    )
    exporter.cpmProjectToBytes.mockResolvedValue(new Uint8Array([1]))
    const { offline } = setupOffline(new Uint8Array(4), makeCpmData('default'))
    setProjectScope(useCoreStore(), 'proj')

    const saving = offline.handleSaveModelOffline()
    await flushPromises()
    setProjectScope(useCoreStore(), 'other')
    releaseSave()
    await saving

    expect(savePlayerModel).toHaveBeenCalledTimes(1)
    expect(useNotificationStore().message).not.toBe('Модель сохранена в игру')
    expect(offline.isSaving.value).toBe(false)
  })
})
