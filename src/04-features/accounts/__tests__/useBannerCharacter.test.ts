import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref, type Ref } from 'vue'
import { flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { asyncProperty, assert as fcAssert, boolean } from 'fast-check'
import {
  useAccountsStore,
  useCoreStore,
  useFiguraStore,
  type CPMData,
} from '@/05-entities'
import type { FiguraAvatarData, UserContentItem } from '@/06-shared'
import { withSetup } from '@/test-support/withSetup'
import { useBannerCharacter, type BannerCharacterApi } from '../useBannerCharacter'
import { setProjectScope } from '@/test-support/projectScope'

const api = vi.hoisted(() => ({
  listSkins: vi.fn(),
  getProfileSkin: vi.fn(),
  getOfflineSkin: vi.fn(),
  getOfflineSkinModel: vi.fn(),
  readFiguraAvatar: vi.fn(),
}))

const shared = vi.hoisted(() => ({
  reportError: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  listSkins: api.listSkins,
  getProfileSkin: api.getProfileSkin,
  getOfflineSkin: api.getOfflineSkin,
  getOfflineSkinModel: api.getOfflineSkinModel,
  readFiguraAvatar: api.readFiguraAvatar,
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  reportError: shared.reportError,
}))

const PNG_BYTES = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x00]
const PNG_DATA_URL = `data:image/png;base64,${btoa(String.fromCharCode(...PNG_BYTES))}`

const encodeModel = (): Uint8Array => new TextEncoder().encode(JSON.stringify({
  resolution: { width: 64, height: 64 },
  elements: [{
    name: 'head',
    type: 'cube',
    uuid: 'cube-head',
    from: [-4, 0, -4],
    to: [4, 8, 4],
    origin: [0, 0, 0],
    rotation: [0, 0, 0],
    faces: { north: { uv: [0, 0, 8, 8], texture: 0 } },
  }],
  outliner: ['cube-head'],
  textures: [{ name: 'skin.png', width: 64, height: 64, uv_width: 64, uv_height: 64, source: PNG_DATA_URL }],
}))

const makeAvatarData = (): FiguraAvatarData => ({
  name: 'alpha',
  authors: ['tekina'],
  description: 'alpha avatar',
  color: '#7a4b8f',
  model: encodeModel(),
})

const makeCpmData = (): CPMData => ({
  config: { skinSize: { x: 64, y: 64 }, elements: [] },
  textureUrl: 'data:image/png;base64,AAAA',
})

const makeSkin = (id: number, overrides: Partial<UserContentItem> = {}): UserContentItem => ({
  id,
  url: `https://skins.example/${id}.png`,
  model: 'classic',
  active: false,
  ...overrides,
})

interface Deferred<T> {
  promise: Promise<T>
  resolve: (value: T) => void
  reject: (reason?: unknown) => void
}

const deferred = <T>(): Deferred<T> => {
  let resolve: (value: T) => void = () => {}
  let reject: (reason?: unknown) => void = () => {}
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

interface BannerHarness {
  character: BannerCharacterApi
  username: Ref<string>
  offline: Ref<boolean>
  cpm: Ref<CPMData | null>
  unmount: () => void
}

const mountCharacter = (options: {
  username?: string
  offline?: boolean
  cpm?: CPMData | null
} = {}): BannerHarness => {
  const username = ref<string>(options.username ?? 'alice')
  const offline = ref<boolean>(options.offline ?? false)
  const cpm = ref<CPMData | null>(options.cpm ?? null)
  const { result, unmount } = withSetup(() => useBannerCharacter(username, offline, cpm))
  return { character: result, username, offline, cpm, unmount }
}

const settle = async (): Promise<void> => {
  await flushPromises()
  await flushPromises()
}

const resetApi = (): void => {
  for (const fn of Object.values(api)) fn.mockReset()
  shared.reportError.mockReset()
}

let blobCounter = 0

beforeEach(() => {
  setActivePinia(createPinia())
  resetApi()
  vi.spyOn(console, 'error').mockImplementation(() => {})
  setProjectScope(useCoreStore(), 'proj')
  useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
  useFiguraStore().select('proj', null)
  blobCounter = 0
  URL.createObjectURL = vi.fn((): string => `blob:mock-${++blobCounter}`)
  URL.revokeObjectURL = vi.fn()
})

afterEach(() => {
  vi.restoreAllMocks()
})

describe('useBannerCharacter', () => {
  it('показывает выбранную CPM-модель раньше Figura и скина', async () => {
    const cpm = makeCpmData()
    useFiguraStore().select('proj', 'alpha')
    api.readFiguraAvatar.mockResolvedValue(makeAvatarData())
    api.listSkins.mockResolvedValue([makeSkin(1, { active: true })])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { character } = mountCharacter({ cpm })
    await settle()

    expect(character.source.value).toEqual({ kind: 'cpm', data: cpm })
    expect(api.readFiguraAvatar).not.toHaveBeenCalled()
    expect(api.listSkins).not.toHaveBeenCalled()
  })

  it('показывает выбранный аватар Figura раньше скина', async () => {
    useFiguraStore().select('proj', 'alpha')
    api.readFiguraAvatar.mockResolvedValue(makeAvatarData())
    api.listSkins.mockResolvedValue([makeSkin(1, { active: true })])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { character } = mountCharacter()
    await settle()

    expect(api.readFiguraAvatar).toHaveBeenCalledWith('proj', 'alpha')
    expect(api.listSkins).not.toHaveBeenCalled()
    const source = character.source.value
    expect(source?.kind).toBe('figura')
    if (source?.kind !== 'figura') throw new Error('ожидался источник figura')
    expect(source.source.texturePng).not.toBeNull()
  })

  it('строит скин активного аккаунта и освобождает прежний blob url', async () => {
    api.listSkins.mockResolvedValue([
      makeSkin(1, { active: false, model: 'classic' }),
      makeSkin(2, { active: true, model: 'slim' }),
    ])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1, 2, 3]))

    const { character, cpm } = mountCharacter()
    await settle()

    expect(api.listSkins).toHaveBeenCalledWith('u-1')
    expect(api.getProfileSkin).toHaveBeenCalledWith('https://skins.example/2.png')
    const source = character.source.value
    expect(source?.kind).toBe('skin')
    if (source?.kind !== 'skin') throw new Error('ожидался источник skin')
    expect(source.url).toBe('blob:mock-1')
    expect(source.slim).toBe(true)

    cpm.value = makeCpmData()
    await settle()

    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:mock-1')
    expect(character.source.value?.kind).toBe('cpm')
  })

  it('освобождает blob url при размонтировании', async () => {
    api.listSkins.mockResolvedValue([makeSkin(1, { active: true })])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { unmount } = mountCharacter()
    await settle()
    unmount()

    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:mock-1')
  })

  it('берёт первый скин, когда активный не помечен', async () => {
    api.listSkins.mockResolvedValue([makeSkin(7), makeSkin(8)])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { character } = mountCharacter()
    await settle()

    expect(api.getProfileSkin).toHaveBeenCalledWith('https://skins.example/7.png')
    expect(character.source.value?.kind).toBe('skin')
  })

  it('для одиночного профиля читает локальный скин и его модель', async () => {
    api.getOfflineSkin.mockResolvedValue(new Uint8Array([1, 2]))
    api.getOfflineSkinModel.mockResolvedValue('slim')

    const { character } = mountCharacter({ offline: true })
    await settle()

    expect(api.getOfflineSkin).toHaveBeenCalledWith('proj')
    expect(api.getOfflineSkinModel).toHaveBeenCalledWith('proj')
    expect(api.listSkins).not.toHaveBeenCalled()
    const source = character.source.value
    expect(source?.kind).toBe('skin')
    if (source?.kind !== 'skin') throw new Error('ожидался источник skin')
    expect(source.slim).toBe(true)
  })

  it('оставляет заглушку, когда локального скина нет', async () => {
    api.getOfflineSkin.mockResolvedValue(new Uint8Array())
    api.getOfflineSkinModel.mockResolvedValue(null)

    const { character } = mountCharacter({ offline: true })
    await settle()

    expect(api.getOfflineSkin).toHaveBeenCalledWith('proj')
    expect(character.source.value).toBeNull()
    expect(URL.createObjectURL).not.toHaveBeenCalled()
    expect(shared.reportError).not.toHaveBeenCalled()
  })

  it('при ошибке чтения Figura откатывается к скину и сообщает об ошибке', async () => {
    useFiguraStore().select('proj', 'alpha')
    api.readFiguraAvatar.mockRejectedValue(new Error('broken avatar'))
    api.listSkins.mockResolvedValue([makeSkin(1, { active: true })])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { character } = mountCharacter()
    await settle()

    expect(shared.reportError).toHaveBeenCalled()
    expect(character.source.value?.kind).toBe('skin')
  })

  it('при ошибке чтения скина оставляет заглушку и не падает', async () => {
    api.listSkins.mockRejectedValue(new Error('ipc down'))

    const { character } = mountCharacter()
    await settle()

    expect(shared.reportError).toHaveBeenCalled()
    expect(character.source.value).toBeNull()
    expect(character.isLoading.value).toBe(false)
  })

  it('не читает скин без выбранного аккаунта', async () => {
    useAccountsStore().session = null

    const { character } = mountCharacter()
    await settle()

    expect(api.listSkins).not.toHaveBeenCalled()
    expect(character.source.value).toBeNull()
  })

  it('перезагружает персонажа при смене аккаунта', async () => {
    api.listSkins.mockResolvedValue([makeSkin(1, { active: true })])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { username } = mountCharacter()
    await settle()

    useAccountsStore().session = { uuid: 'u-2', username: 'bob' }
    username.value = 'bob'
    await settle()

    expect(api.listSkins).toHaveBeenLastCalledWith('u-2')
  })

  it('загружает скин, когда сессия появляется для того же имени аккаунта', async () => {
    useAccountsStore().session = null
    api.listSkins.mockResolvedValue([makeSkin(1, { active: true })])
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))
    const { character } = mountCharacter({ username: 'alice' })
    await settle()

    expect(api.listSkins).not.toHaveBeenCalled()
    expect(character.source.value).toBeNull()

    useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
    await settle()

    expect(api.listSkins).toHaveBeenCalledWith('u-1')
    expect(character.source.value?.kind).toBe('skin')
  })

  it('отбрасывает поздний ответ скина старого аккаунта', async () => {
    const first = deferred<UserContentItem[]>()
    const second = deferred<UserContentItem[]>()
    api.listSkins
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise)
    api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))

    const { username } = mountCharacter()
    await settle()

    useAccountsStore().session = { uuid: 'u-2', username: 'bob' }
    username.value = 'bob'
    await settle()

    second.resolve([makeSkin(2, { active: true })])
    await settle()
    first.resolve([makeSkin(1, { active: true })])
    await settle()

    expect(api.getProfileSkin).toHaveBeenCalledWith('https://skins.example/2.png')
    expect(api.getProfileSkin).not.toHaveBeenCalledWith('https://skins.example/1.png')
  })

  it('всегда выбирает источник по приоритету CPM, Figura, скин', async () => {
    await fcAssert(
      asyncProperty(boolean(), boolean(), boolean(), async (hasCpm, hasFigura, hasSkin) => {
        setActivePinia(createPinia())
        resetApi()
        setProjectScope(useCoreStore(), 'proj')
        useAccountsStore().session = { uuid: 'u-1', username: 'alice' }
        useFiguraStore().select('proj', hasFigura ? 'alpha' : null)
        api.readFiguraAvatar.mockResolvedValue(makeAvatarData())
        api.listSkins.mockResolvedValue(hasSkin ? [makeSkin(1, { active: true })] : [])
        api.getProfileSkin.mockResolvedValue(new Uint8Array([1]))
        const cpm = hasCpm ? makeCpmData() : null
        const { character, unmount } = mountCharacter({ cpm })
        await settle()
        const expected = hasCpm ? 'cpm' : hasFigura ? 'figura' : hasSkin ? 'skin' : null
        expect(character.source.value?.kind ?? null).toBe(expected)
        unmount()
      }),
      { numRuns: 20 },
    )
  })
})
