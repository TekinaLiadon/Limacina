import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import type { CPMData } from '@/05-entities'
import { useCpmViewer, useFiguraViewer, useSkinViewer } from '@/04-features'
import type { FiguraViewerSource } from '@/04-features/figura/useFiguraViewer'
import BannerCharacter from '../BannerCharacter.vue'

vi.mock('@/04-features', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/04-features')>()),
  useSkinViewer: vi.fn(),
  useCpmViewer: vi.fn(),
  useFiguraViewer: vi.fn(),
}))

const makeCpmData = (): CPMData => ({
  config: { skinSize: { x: 64, y: 64 }, elements: [] },
  textureUrl: 'data:image/png;base64,AAAA',
})

const makeLayeredCpmData = (): CPMData => ({
  config: {
    skinSize: { x: 64, y: 64 },
    elements: [{
      id: 'head',
      name: 'Head',
      pos: { x: 0, y: 0, z: 0 },
      rotation: { x: 0, y: 0, z: 0 },
      storeID: 1,
      children: [{
        name: 'Hat',
        size: { x: 8, y: 8, z: 8 },
        offset: { x: 0, y: 0, z: 0 },
        pos: { x: 0, y: 0, z: 0 },
        rotation: { x: 0, y: 0, z: 0 },
        scale: { x: 1, y: 1, z: 1 },
        storeID: 7,
        children: [{
          name: 'Glow',
          size: { x: 2, y: 2, z: 2 },
          offset: { x: 0, y: 0, z: 0 },
          pos: { x: 0, y: 0, z: 0 },
          rotation: { x: 0, y: 0, z: 0 },
          scale: { x: 1, y: 1, z: 1 },
          storeID: 9,
        }],
      }],
    }],
  },
  textureUrl: 'data:image/png;base64,AAAA',
})

const makeFiguraSource = (): FiguraViewerSource => ({
  model: {
    resolution: { width: 64, height: 64 },
    textureSize: { width: 64, height: 64 },
    nodes: [],
    roots: [],
  },
  texturePng: null,
})

type BannerCharacterProps = InstanceType<typeof BannerCharacter>['$props']

const mountCharacter = (props: BannerCharacterProps) => mount(BannerCharacter, { props })

beforeEach(() => {
  vi.mocked(useSkinViewer).mockReset()
  vi.mocked(useCpmViewer).mockReset()
  vi.mocked(useFiguraViewer).mockReset()
})

afterEach(() => {
  vi.restoreAllMocks()
})

describe('BannerCharacter', () => {
  it('рисует тень под ногами только токенами главной', () => {
    const colors = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
    const widget = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/BannerCharacter.vue'), 'utf-8')

    for (const declaration of [
      '--home-character-shadow-width: 80px;',
      '--home-character-shadow-height: 34px;',
      '--home-character-shadow-top: 68px;',
      '--home-character-shadow-blur: 5px;',
      '--home-character-shadow-opacity: 0.28;',
    ]) {
      expect(colors).toContain(declaration)
    }
    expect(widget).toContain('var(--home-character-shadow-width)')
    expect(widget).toContain('var(--home-character-shadow-height)')
    expect(widget).toContain('var(--home-character-shadow-top)')
    expect(widget).toContain('var(--home-character-shadow-blur)')
    expect(widget).toContain('var(--home-character-shadow-opacity)')
  })

  it('передаёт прозрачный фон во все три сцены вьюера', () => {
    mountCharacter({ source: { kind: 'skin', url: 'blob:skin', slim: false } })
    expect(vi.mocked(useSkinViewer).mock.calls[0]?.[0]?.options?.background).toBe('transparent')
    vi.mocked(useSkinViewer).mockReset()

    mountCharacter({ source: { kind: 'cpm', data: makeCpmData() } })
    expect(vi.mocked(useCpmViewer).mock.calls[0]?.[0]?.options?.background).toBe('transparent')
    vi.mocked(useCpmViewer).mockReset()

    mountCharacter({ source: { kind: 'figura', source: makeFiguraSource() } })
    expect(vi.mocked(useFiguraViewer).mock.calls[0]?.[3]?.background).toBe('transparent')
  })

  it('контейнер декоративный, с тенью и без текстового эквивалента', () => {
    const wrapper = mountCharacter({ source: null })
    const root = wrapper.find('.banner-character')

    expect(root.exists()).toBe(true)
    expect(root.attributes('aria-hidden')).toBe('true')
    expect(wrapper.find('.banner-character__shadow').exists()).toBe(true)
    expect(root.text()).toBe('')
  })

  it('показывает заглушку, пока источник пуст, и убирает её с источником', async () => {
    const wrapper = mountCharacter({ source: null, isLoading: true })
    expect(wrapper.find('.banner-character__placeholder').exists()).toBe(true)

    const idle = mountCharacter({ source: null, isLoading: false })
    expect(idle.find('.banner-character__placeholder').exists()).toBe(true)

    await wrapper.setProps({ source: { kind: 'skin', url: 'blob:skin', slim: false } })
    expect(wrapper.find('.banner-character__placeholder').exists()).toBe(false)
  })

  it('отдаёт скин в сцену с url и признаком slim', () => {
    mountCharacter({ source: { kind: 'skin', url: 'blob:skin', slim: true } })

    const [call] = vi.mocked(useSkinViewer).mock.calls
    expect(call).toBeDefined()
    if (!call) throw new Error('сцена скина не создана')
    const [{ container, skinUrl, slim }] = call
    expect(container.value).toBeInstanceOf(HTMLDivElement)
    expect(skinUrl.value).toBe('blob:skin')
    expect(slim.value).toBe(true)
  })

  it('отдаёт CPM-модель в сцену CPM', () => {
    const cpm = makeCpmData()
    mountCharacter({ source: { kind: 'cpm', data: cpm } })

    const [call] = vi.mocked(useCpmViewer).mock.calls
    expect(call).toBeDefined()
    if (!call) throw new Error('сцена CPM не создана')
    const [{ container, cpmData }] = call
    expect(container.value).toBeInstanceOf(HTMLDivElement)
    expect(cpmData.value).toBe(cpm)
  })

  it('передаёт в CPM-сцену все storeID слоёв модели, чтобы меши не скрывались', () => {
    const cpm = makeLayeredCpmData()
    mountCharacter({ source: { kind: 'cpm', data: cpm } })

    const [call] = vi.mocked(useCpmViewer).mock.calls
    if (!call) throw new Error('сцена CPM не создана')
    const [{ activeLayerIds }] = call
    expect(activeLayerIds.value).toEqual([7, 9])
  })

  it('отдаёт аватар в сцену Figura', () => {
    const figura = makeFiguraSource()
    mountCharacter({ source: { kind: 'figura', source: figura } })

    const [call] = vi.mocked(useFiguraViewer).mock.calls
    expect(call).toBeDefined()
    if (!call) throw new Error('сцена Figura не создана')
    expect(call[1].value).toBe(figura)
  })

  it('не передаёт данные чужого источника в сцены', () => {
    mountCharacter({ source: { kind: 'skin', url: 'blob:skin', slim: false } })

    expect(useSkinViewer).toHaveBeenCalled()
    const [cpmCall] = vi.mocked(useCpmViewer).mock.calls
    if (cpmCall) expect(cpmCall[0].cpmData.value).toBeNull()
    const [figuraCall] = vi.mocked(useFiguraViewer).mock.calls
    if (figuraCall) expect(figuraCall[1].value).toBeNull()
  })
})
