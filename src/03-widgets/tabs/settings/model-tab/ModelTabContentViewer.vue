<script setup lang="ts">
import UserContentViewer from '../UserContentViewer.vue'
import type { ModelTabContentModel } from './useModelTabContent'

const props = withDefaults(defineProps<{
  model: ModelTabContentModel
  formatHint: string
  listTitle: string
  dropHint?: string
  showModelName?: boolean
}>(), {
  dropHint: '',
  showModelName: false,
})

const {
  isDragOver,
  isOffline,
  errorMessage,
  hasModel,
  selectLabel,
  isApplyBusy,
  isMutating,
  modelName,
  uploadedModels,
  isListLoading,
  listError,
  selectCpmFile,
  resetCpm,
  handleApply,
  handleActivateModel,
  handleCopyUrl,
  handleDeleteModel,
  loadList,
} = props.model
</script>

<template>
  <UserContentViewer
    :is-drag-over="isDragOver"
    :is-offline="isOffline"
    offline-notice="Локальный профиль: модель сохраняется в игру без отправки на сервер"
    :error-message="errorMessage"
    :has-content="hasModel"
    :select-label="selectLabel"
    server-action-label="Отправить"
    offline-action-label="Сохранить в игру"
    :is-server-action-busy="isApplyBusy"
    :is-offline-action-busy="isApplyBusy"
    :is-mutating="isMutating"
    reset-label="Сбросить модель"
    :drop-hint="props.dropHint"
    :model-name="props.showModelName ? modelName : ''"
    :format-hint="props.formatHint"
    :list-title="props.listTitle"
    :items="uploadedModels"
    :is-list-loading="isListLoading"
    :list-error="listError"
    @select="selectCpmFile"
    @server-action="handleApply"
    @offline-action="handleApply"
    @reset="resetCpm"
    @activate="handleActivateModel"
    @copy="handleCopyUrl"
    @delete="handleDeleteModel"
    @retry="loadList"
  >
    <template #viewer>
      <slot name="viewer" />
    </template>
    <template #details>
      <slot name="details" />
    </template>
  </UserContentViewer>
</template>
