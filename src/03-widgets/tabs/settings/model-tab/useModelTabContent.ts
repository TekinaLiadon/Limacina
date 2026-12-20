import { computed } from 'vue'
import type { ModelFormat } from '@/06-shared'
import { useCpmSettings, useModelUserContent, useOfflineCpmModel } from '@/04-features'
import { MODEL_MAX_BYTES } from './copy'

interface ModelTabContentOptions {
  format: ModelFormat
  active: () => boolean
  accept?: string
  extensions?: string[]
}

export function useModelTabContent(options: ModelTabContentOptions) {
  const content = useModelUserContent()
  const settings = useCpmSettings(content, {
    format: options.format,
    maxBytes: MODEL_MAX_BYTES,
    active: options.active,
    ...(options.accept === undefined ? {} : { accept: options.accept }),
    ...(options.extensions === undefined ? {} : { extensions: options.extensions }),
  })
  const { cpmData, cpmFileBytes, cpmSkinPng, modelName, errorMessage } = settings
  const { isSaving, handleSaveModelOffline } = useOfflineCpmModel({
    cpmFileBytes,
    cpmData,
    cpmSkinPng,
    modelName,
    errorMessage,
    format: options.format,
  })

  const hasModel = computed((): boolean => cpmData.value !== null)
  const selectLabel = computed((): string => (hasModel.value ? 'Заменить модель' : 'Загрузить модель'))
  const isApplyBusy = computed((): boolean =>
    settings.isOffline.value ? isSaving.value : settings.isUploading.value)
  const handleApply = (): Promise<void> =>
    settings.isOffline.value ? handleSaveModelOffline() : settings.handleUploadModel()

  return {
    ...settings,
    hasModel,
    selectLabel,
    isApplyBusy,
    handleApply,
  }
}

export type ModelTabContentModel = ReturnType<typeof useModelTabContent>
