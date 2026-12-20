import { onBeforeUnmount, ref, watch, type Ref } from 'vue'
import {
  useAccountsStore,
  useCoreStore,
  useFiguraStore,
  type CPMData,
} from '@/05-entities'
import { reportError, useAsyncRaceGuard, type UserContentItem } from '@/06-shared'
import {
  getOfflineSkin,
  getOfflineSkinModel,
  getProfileSkin,
  listSkins,
  readFiguraAvatar,
} from '@/06-shared/api'
import { parseFiguraModel } from '@/04-features/figura/figuraParser'
import type { FiguraViewerSource } from '@/04-features/figura/useFiguraViewer'

interface BannerCharacterSkinSource {
  kind: 'skin'
  url: string
  slim: boolean
}

interface BannerCharacterCpmSource {
  kind: 'cpm'
  data: CPMData
}

interface BannerCharacterFiguraSource {
  kind: 'figura'
  source: FiguraViewerSource
}

export type BannerCharacterSource =
  | BannerCharacterSkinSource
  | BannerCharacterCpmSource
  | BannerCharacterFiguraSource

export interface BannerCharacterApi {
  source: Ref<BannerCharacterSource | null>
  isLoading: Ref<boolean>
}

const FIGURA_LOAD_ERROR = 'Не удалось прочитать аватар Figura'
const ACCOUNT_SKIN_LOAD_ERROR = 'Не удалось прочитать скин аккаунта'
const OFFLINE_SKIN_LOAD_ERROR = 'Не удалось прочитать скин профиля'

export function useBannerCharacter(
  username: Ref<string>,
  offline: Ref<boolean>,
  selectedCpmModel: Ref<CPMData | null> = ref<CPMData | null>(null),
): BannerCharacterApi {
  const coreStore = useCoreStore()
  const accountsStore = useAccountsStore()
  const figuraStore = useFiguraStore()

  const source = ref<BannerCharacterSource | null>(null)
  const isLoading = ref<boolean>(false)
  const guard = useAsyncRaceGuard()
  let skinUrl: string | null = null

  const releaseSkinUrl = (): void => {
    if (skinUrl === null) return
    URL.revokeObjectURL(skinUrl)
    skinUrl = null
  }

  const clearSource = (): void => {
    releaseSkinUrl()
    source.value = null
  }

  const showSkin = (bytes: Uint8Array, slim: boolean): void => {
    releaseSkinUrl()
    if (bytes.length === 0) {
      source.value = null
      return
    }
    skinUrl = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }))
    source.value = { kind: 'skin', url: skinUrl, slim }
  }

  const activeSkin = (skins: UserContentItem[]): UserContentItem | null =>
    skins.find((item) => item.active) ?? skins[0] ?? null

  const loadAccountSkin = async (generation: number): Promise<void> => {
    const { session } = accountsStore
    if (session === null) {
      clearSource()
      return
    }

    const skin = activeSkin(await listSkins(session.uuid))
    if (!guard.isCurrent(generation)) return
    if (skin === null) {
      clearSource()
      return
    }

    const bytes = await getProfileSkin(skin.url)
    if (!guard.isCurrent(generation)) return
    showSkin(bytes, skin.model === 'slim')
  }

  const loadOfflineSkin = async (generation: number, project: string): Promise<void> => {
    const bytes = await getOfflineSkin(project)
    if (!guard.isCurrent(generation)) return
    const model = await getOfflineSkinModel(project)
    if (!guard.isCurrent(generation)) return
    showSkin(bytes, model === 'slim')
  }

  const readFigura = async (
    generation: number,
    project: string,
    name: string,
  ): Promise<BannerCharacterFiguraSource | null> => {
    try {
      const avatar = await readFiguraAvatar(project, name)
      const parsed = parseFiguraModel(avatar.model)
      return {
        kind: 'figura',
        source: { model: parsed.model, texturePng: parsed.texturePng },
      }
    } catch (e: unknown) {
      if (guard.isCurrent(generation)) reportError(FIGURA_LOAD_ERROR, e)
      return null
    }
  }

  const load = async (): Promise<void> => {
    const generation = guard.next()
    const cpm = selectedCpmModel.value
    if (cpm !== null) {
      releaseSkinUrl()
      source.value = { kind: 'cpm', data: cpm }
      isLoading.value = false
      return
    }

    const project = coreStore.currentProject
    const figuraName = figuraStore.selectedName
    if (project && figuraName !== null) {
      const figura = await readFigura(generation, project, figuraName)
      if (!guard.isCurrent(generation)) return
      if (figura !== null) {
        releaseSkinUrl()
        source.value = figura
        isLoading.value = false
        return
      }
    }

    isLoading.value = true
    try {
      if (offline.value) {
        if (project) await loadOfflineSkin(generation, project)
        else clearSource()
      } else {
        await loadAccountSkin(generation)
      }
    } catch (e: unknown) {
      if (!guard.isCurrent(generation)) return
      clearSource()
      reportError(offline.value ? OFFLINE_SKIN_LOAD_ERROR : ACCOUNT_SKIN_LOAD_ERROR, e)
    } finally {
      if (guard.isCurrent(generation)) isLoading.value = false
    }
  }

  watch(
    () => [
      username.value,
      offline.value,
      selectedCpmModel.value,
      figuraStore.selectedName,
      coreStore.currentProject,
      accountsStore.session,
    ],
    () => {
      void load()
    },
    { immediate: true },
  )

  onBeforeUnmount(() => {
    guard.cancel()
    releaseSkinUrl()
  })

  return { source, isLoading }
}
