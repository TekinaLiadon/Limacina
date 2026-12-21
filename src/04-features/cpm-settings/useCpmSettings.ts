import { ref, computed, shallowRef, watch, onScopeDispose } from 'vue'
import {
  captureProjectScope,
  getPathBaseName,
  runScopedAction,
  type ModelFormat,
  type ProjectScope,
  type UserContentItem,
} from '@/06-shared'
import {
  filterByFormat,
  useCoreStore,
  useNotificationStore,
  type CPMAnimEnc,
  type CPMAnimation,
  type CPMChild,
  type CPMConfig,
  type CPMData,
  type CPMElement,
  type CPMVec3,
} from '@/05-entities'
import { readCpmProjectFile, savePlayerModel } from '@/06-shared/api'
import { bytesToBase64 } from '@/04-features/cpm-convert/cpmBinaryWriter'
import { cpmConfigToLinkBytes, cpmProjectToLinkBase64 } from '@/04-features/cpm-convert/cpmProjectExporter'
import { parseBbmodel } from '@/04-features/cpm-convert/bbmodelParser'
import { useModelUserContent, type ModelUserContent } from '@/04-features/user-content/useUserContent'
import { useUserContentFile } from '@/04-features/user-content/useUserContentFile'
import { createPreviewBlobHolder } from '@/04-features/user-content/previewUrls'
import {
  createConfirmedContentActions,
  createTextureErrorSetter,
} from '@/04-features/user-content/contentSettingsActions'
import { parseCpmProjectFile } from './cpmProjectParser'

export interface CpmLayer {
  storeId: number | null
  name: string
  visible: boolean
  empty: boolean
  group: string
}

export interface CpmLayerTabItem {
  id: string
  label: string
  disabled: boolean
}

export interface CpmLayerPanelData {
  tabs: string[]
  [tab: string]: unknown
}

const TEXTURE_LOAD_ERROR = 'Не удалось загрузить текстуру модели'
const BBMODEL_NO_TEXTURE_ERROR = 'В файле .bbmodel нет текстуры модели'

const LAYER_GROUP_LABELS: Record<string, string> = {
  head: 'Голова',
  body: 'Тело',
  left_arm: 'Левая рука',
  right_arm: 'Правая рука',
  left_leg: 'Левая нога',
  right_leg: 'Правая нога',
  custom_part: 'Дополнительно',
}

const layerGroupLabel = (element: CPMElement): string => {
  const name = typeof element.name === 'string' ? element.name.trim() : ''
  if (name !== '') return name
  if (element.customPart === true || element.dup === true) return 'Дополнительно'
  const id = typeof element.id === 'string' ? element.id : ''
  return LAYER_GROUP_LABELS[id.toLowerCase()] || id || 'Без группы'
}

const isZeroVec = (v: CPMVec3): boolean => v.x === 0 && v.y === 0 && v.z === 0

function collectLayers(children: CPMChild[] | undefined, group: string, result: CpmLayer[]): void {
  if (!children) return
  for (const child of children) {
    const empty = child.size !== undefined && isZeroVec(child.size)
    result.push({
      storeId: child.storeID ?? null,
      name: child.name,
      visible: !empty,
      empty,
      group,
    })
    collectLayers(child.children, group, result)
  }
}

export interface CpmSettingsOptions {
  format?: ModelFormat
  accept?: string
  extensions?: string[]
  maxBytes?: number
  active?: (() => boolean) | undefined
  isDropEnabled?: (() => boolean) | undefined
}

const DEFAULT_ACCEPT = '.cpmproject,.bbmodel'
const DEFAULT_EXTENSIONS = ['cpmproject', 'bbmodel']
const DEFAULT_MAX_BYTES = 4 * 1024 * 1024

interface ApplyModelParams {
  config: CPMConfig
  textureBlob: Blob
  animations: CPMAnimation[]
  animEnc: CPMAnimEnc | null
  bytes: Uint8Array
  name: string
}

export function useCpmSettings(
  content: ModelUserContent = useModelUserContent(),
  options: CpmSettingsOptions = {},
) {
  const coreStore = useCoreStore()
  const notification = useNotificationStore()
  const format: ModelFormat = options.format ?? 'cpm'

  const cpmData = shallowRef<CPMData | null>(null)
  const cpmFileBytes = ref<Uint8Array | null>(null)
  const cpmSkinPng = ref<Uint8Array | null>(null)
  const cpmFileName = ref<string>('')
  const isUploading = ref<boolean>(false)
  const isActivating = ref<boolean>(false)
  const isMutating = computed((): boolean => content.isMutating.value || isActivating.value)
  const showEmptyLayers = ref<boolean>(false)
  const hiddenLayerIds = ref<Set<number>>(new Set())

  const modelName = computed((): string => cpmFileName.value.trim() || 'Модель')

  const allLayers = computed((): CpmLayer[] => {
    if (!cpmData.value) return []

    const layers: CpmLayer[] = []
    cpmData.value.config.elements.forEach((element) => {
      collectLayers(element.children, layerGroupLabel(element), layers)
    })
    return layers.map((layer) => ({
      ...layer,
      visible: !layer.empty && !(layer.storeId !== null && hiddenLayerIds.value.has(layer.storeId)),
    }))
  })

  const displayLayers = computed((): CpmLayer[] =>
    showEmptyLayers.value ? allLayers.value : allLayers.value.filter((layer) => !layer.empty),
  )

  const activeLayerIds = computed((): number[] =>
    allLayers.value
      .filter((layer) => layer.visible)
      .map((layer) => layer.storeId)
      .filter((storeId): storeId is number => storeId !== null),
  )

  const layerPanelData = computed((): CpmLayerPanelData => {
    const grouped = new Map<string, CpmLayerTabItem[]>()
    for (const layer of displayLayers.value) {
      const tab = layer.group || 'Без группы'
      const items = grouped.get(tab) ?? []
      if (items.length === 0) grouped.set(tab, items)
      const id = layer.storeId === null ? `${tab}:${items.length}` : String(layer.storeId)
      items.push({ id, label: layer.name, disabled: layer.storeId === null })
    }
    return {
      tabs: [...grouped.keys()],
      ...Object.fromEntries(grouped),
    }
  })

  const visibleLayerKeys = computed((): string[] =>
    activeLayerIds.value.map((storeId) => String(storeId)),
  )

  const toggleLayer = (storeId: number | null): void => {
    if (storeId === null) return
    const next = new Set(hiddenLayerIds.value)
    if (next.has(storeId)) {
      next.delete(storeId)
    } else {
      next.add(storeId)
    }
    hiddenLayerIds.value = next
  }

  const setVisibleLayerKeys = (next: string[]): void => {
    const nextSet = new Set(next)
    for (const layer of displayLayers.value) {
      if (layer.storeId === null) continue
      const visible = nextSet.has(String(layer.storeId))
      if (visible !== layer.visible) toggleLayer(layer.storeId)
    }
  }

  const setTextureError = createTextureErrorSetter(content.errorMessage, TEXTURE_LOAD_ERROR)

  watch(cpmData, (data): void => {
    if (!data) {
      hiddenLayerIds.value = new Set()
      return
    }
    const known = new Set<number>()
    allLayers.value.forEach((layer) => {
      if (layer.storeId !== null) known.add(layer.storeId)
    })
    hiddenLayerIds.value = new Set([...hiddenLayerIds.value].filter((id) => known.has(id)))
  })

  const previews = createPreviewBlobHolder({
    getCurrentUrl: (): string | null => cpmData.value?.textureUrl ?? null,
  })

  let isDisposed = false
  let applyGeneration = 0
  let readScope: ProjectScope | null = null

  function applyModel({
    config,
    textureBlob,
    animations,
    animEnc,
    bytes,
    name,
  }: ApplyModelParams): void {
    if (isDisposed) return
    const textureUrl = URL.createObjectURL(textureBlob)
    previews.releaseCurrent()
    cpmData.value = { config, textureUrl, animations, animEnc }
    cpmFileBytes.value = bytes
    cpmFileName.value = name
  }

  const isPanelActive = (): boolean => options.active?.() ?? true

  const { isDragOver, openFileDialog, loadFromPath } = useUserContentFile({
    accept: options.accept ?? DEFAULT_ACCEPT,
    extensions: options.extensions ?? DEFAULT_EXTENSIONS,
    maxBytes: options.maxBytes ?? DEFAULT_MAX_BYTES,
    dropEnabled: options.isDropEnabled ?? isPanelActive,
    readFile: async (path: string): Promise<Uint8Array> => {
      readScope = captureProjectScope((): string => coreStore.currentProject)
      return readCpmProjectFile(path)
    },
    processFile: async (bytes: Uint8Array, name: string): Promise<void> => {
      const scope = readScope
      readScope = null
      const generation = applyGeneration
      cpmSkinPng.value = null
      if (/\.bbmodel$/i.test(name)) {
        const model = parseBbmodel(bytes)
        if (model.skinPng === null) throw new Error(BBMODEL_NO_TEXTURE_ERROR)
        if (scope === null || !scope.isCurrent() || applyGeneration !== generation) return
        cpmSkinPng.value = model.skinPng
        applyModel({
          config: model.config,
          textureBlob: new Blob([model.skinPng]),
          animations: model.animations,
          animEnc: null,
          bytes,
          name: name.replace(/\.bbmodel$/i, ''),
        })
        return
      }
      const project = await parseCpmProjectFile(bytes)
      if (scope === null || !scope.isCurrent() || applyGeneration !== generation) return
      applyModel({
        config: project.config,
        textureBlob: project.textureBlob,
        animations: project.animations,
        animEnc: project.animEnc,
        bytes,
        name: name.replace(/\.cpmproject$/i, ''),
      })
    },
    errorMessage: content.errorMessage,
  })

  const selectCpmFile = (): void => {
    readScope = captureProjectScope((): string => coreStore.currentProject)
    openFileDialog()
  }

  watch((): string | null => coreStore.pendingCpmProjectPath, (path: string | null): void => {
    if (!path) return
    coreStore.setPendingCpmProjectPath(null)
    readScope = captureProjectScope((): string => coreStore.currentProject)
    void loadFromPath(path)
  }, { immediate: true })

  function resetCpmState(): void {
    applyGeneration += 1
    readScope = null
    previews.releaseCurrent()

    cpmData.value = null
    cpmFileBytes.value = null
    cpmSkinPng.value = null
    cpmFileName.value = ''
    hiddenLayerIds.value = new Set()
    isUploading.value = false
    isActivating.value = false
    content.errorMessage.value = ''
  }

  const confirmedActions = createConfirmedContentActions(notification, content, {
    reset: 'Сбросить текущую модель?',
    delete: 'Удалить модель из списка загруженных?',
  })

  const resetCpm = (): Promise<void> => confirmedActions.runReset(resetCpmState)

  const handleDeleteModel = (id: number): Promise<void> => confirmedActions.runDelete(id)

  const rollbackUploadedModel = async (item: UserContentItem): Promise<void> => {
    if (item.id === null || item.id === undefined) return
    await content.handleDelete(item.id)
  }

  const handleUploadModel = async (): Promise<void> => {
    if (!cpmFileBytes.value || !cpmData.value) return
    if (isUploading.value) return

    const scope = captureProjectScope((): string => coreStore.currentProject)
    let uploaded: UserContentItem | null = null
    await runScopedAction({
      scope,
      busyFlag: isUploading,
      errorTarget: content.errorMessage,
      errorMessage: 'Не удалось сохранить модель',
      run: async (): Promise<boolean> => {
        try {
          const bytes = cpmFileBytes.value
          const data = cpmData.value
          if (!bytes || !data) return false
          const skinPng = cpmSkinPng.value
          const base64 = skinPng !== null
            ? bytesToBase64(cpmConfigToLinkBytes(data.config, skinPng, { animations: data.animations ?? [] }))
            : await cpmProjectToLinkBase64(bytes, data)
          uploaded = await content.handleUpload(base64)
          if (uploaded === null) return false

          await savePlayerModel(scope.project, {
            name: modelName.value,
            url: uploaded.url,
            modelId: uploaded.id ?? null,
            slim: data.config.skinType === 'slim',
            format,
            data: null,
          })
          return true
        } catch (e: unknown) {
          if (uploaded !== null) await rollbackUploadedModel(uploaded)
          throw e
        }
      },
      apply: (saved: boolean): void => {
        if (saved) notification.show('Модель добавлена в игру')
      },
    })
  }

  watch((): string => coreStore.currentProject, (): void => {
    resetCpmState()
  })

  const uploadedModels = computed((): UserContentItem[] =>
    filterByFormat(content.items.value, format),
  )

  const modelNameOf = (item: UserContentItem): string => {
    const base = getPathBaseName(item.url)
    return base.replace(/\.(cpmproject|bbmodel|cpm|txt)$/i, '') || base
  }

  const handleActivateModel = async (item: UserContentItem): Promise<void> => {
    const { id } = item
    if (id === null || id === undefined || isActivating.value) return
    const scope = captureProjectScope((): string => coreStore.currentProject)
    await runScopedAction({
      scope,
      busyFlag: isActivating,
      errorTarget: content.errorMessage,
      errorMessage: 'Не удалось выбрать модель',
      run: async (): Promise<boolean> => {
        await savePlayerModel(scope.project, {
          name: modelNameOf(item),
          url: item.url,
          modelId: id,
          slim: false,
          format: item.format ?? format,
          data: null,
        })
        return true
      },
      apply: async (saved: boolean): Promise<void> => {
        if (!saved) return
        notification.show('Модель выбрана для игры')
        await content.loadItems()
      },
    })
  }

  if (isPanelActive()) {
    void content.loadItems()
  } else {
    watch(isPanelActive, (active: boolean, was: boolean): void => {
      if (active && !was) void content.loadItems()
    })
  }

  onScopeDispose((): void => {
    isDisposed = true
    resetCpmState()
  })

  return {
    cpmData,
    cpmFileBytes,
    cpmSkinPng,
    modelName,
    errorMessage: content.errorMessage,
    showEmptyLayers,
    displayLayers,
    activeLayerIds,
    layerPanelData,
    visibleLayerKeys,
    setVisibleLayerKeys,
    toggleLayer,
    setTextureError,
    isUploading,
    isActivating,
    isMutating,
    isOffline: content.isOffline,
    uploadedModels,
    isListLoading: content.isListLoading,
    listError: content.listError,
    loadList: content.loadItems,
    isDragOver,
    selectCpmFile,
    resetCpm,
    loadFromPath,
    handleUploadModel,
    handleActivateModel,
    handleDeleteModel,
    handleCopyUrl: content.handleCopyUrl,
  }
}
