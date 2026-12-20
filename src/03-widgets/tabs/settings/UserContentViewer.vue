<script setup lang="ts">
import { Button, type UserContentItem } from '@/06-shared'

import UserContentList from './UserContentList.vue'

const props = withDefaults(defineProps<{
  isDragOver: boolean
  isOffline: boolean
  offlineNotice: string
  errorMessage: string
  hasContent: boolean
  selectLabel: string
  serverActionLabel: string | null
  offlineActionLabel: string | null
  isServerActionBusy: boolean
  isOfflineActionBusy: boolean
  isServerActionDisabled?: boolean
  isOfflineActionDisabled?: boolean
  resetLabel: string
  dropHint?: string
  modelName?: string
  formatHint: string
  listTitle: string
  items: UserContentItem[]
  isListLoading: boolean
  listError: string
  isMutating?: boolean
}>(), {
  isServerActionDisabled: false,
  isOfflineActionDisabled: false,
  dropHint: '',
  modelName: '',
  isMutating: false,
})

const emit = defineEmits<{
  select: []
  serverAction: []
  offlineAction: []
  reset: []
  activate: [item: UserContentItem]
  copy: [url: string]
  delete: [id: number]
  retry: []
}>()
</script>

<template>
  <div class="user-content-viewer" :class="{ 'user-content-viewer--single': !$slots.viewer }">
    <div v-if="$slots.viewer" class="user-content-viewer__viewer">
      <slot name="viewer" />
      <div v-if="props.isDragOver" class="user-content-viewer__drop-overlay">Отпустите файл</div>
    </div>
    <div v-else-if="props.isDragOver" class="user-content-viewer__drop-overlay">Отпустите файл</div>

    <div class="user-content-viewer__side">
      <p v-if="props.dropHint !== ''" class="user-content-viewer__hint">{{ props.dropHint }}</p>
      <p v-if="props.isOffline" class="user-content-viewer__notice">{{ props.offlineNotice }}</p>

      <div class="user-content-viewer__actions">
        <Button class="btn-primary user-content-viewer__btn" @click="emit('select')">
          {{ props.selectLabel }}
        </Button>
        <Button
          v-if="props.hasContent && !props.isOffline && props.serverActionLabel !== null"
          class="btn-secondary user-content-viewer__btn user-content-viewer__btn--upload"
          :is-loading="props.isServerActionBusy"
          :is-disabled="props.isServerActionBusy || (props.isServerActionDisabled ?? false)"
          @click="emit('serverAction')"
        >
          {{ props.serverActionLabel }}
        </Button>
        <Button
          v-if="props.hasContent && props.isOffline && props.offlineActionLabel !== null"
          class="btn-secondary user-content-viewer__btn user-content-viewer__btn--upload"
          :is-loading="props.isOfflineActionBusy"
          :is-disabled="props.isOfflineActionBusy || (props.isOfflineActionDisabled ?? false)"
          @click="emit('offlineAction')"
        >
          {{ props.offlineActionLabel }}
        </Button>
        <Button
          v-if="props.hasContent"
          class="btn-quiet user-content-viewer__btn user-content-viewer__btn--reset"
          @click="emit('reset')"
        >
          {{ props.resetLabel }}
        </Button>
      </div>

      <p v-if="props.hasContent && props.modelName !== ''" class="user-content-viewer__model-name">
        {{ props.modelName }}
      </p>

      <p class="user-content-viewer__format">{{ props.formatHint }}</p>
      <slot name="details" />

      <p v-if="props.errorMessage !== ''" class="user-content-viewer__error" role="alert">
        {{ props.errorMessage }}
      </p>

      <UserContentList
        v-if="!props.isOffline"
        :title="props.listTitle"
        :items="props.items"
        :is-loading="props.isListLoading"
        :error="props.listError"
        :is-mutating="props.isMutating"
        @activate="emit('activate', $event)"
        @copy="emit('copy', $event)"
        @delete="emit('delete', $event)"
        @retry="emit('retry')"
      />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';
@use '@/01-app/assets/breakpoints';

.user-content-viewer {
  position: relative;
  display: grid;
  grid-template-columns: calc(var(--space-48) * 5) minmax(0, 1fr);
  gap: var(--space-20);
  align-items: start;
  width: 100%;

  &--single {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__viewer {
    position: relative;
    min-width: 0;
  }

  &__drop-overlay {
    @include mixins.drop-overlay;
  }

  &__side {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    min-width: 0;
  }

  &__hint {
    @include mixins.caption-hint(left);
  }

  &__notice {
    @include mixins.notice(accent);

    margin: 0;
  }

  &__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8);
  }

  &__model-name {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
  }

  &__format {
    @include mixins.caption-hint(left);
  }

  &__error {
    @include mixins.error-box;

    margin: 0;
  }

  @include breakpoints.media-under-md {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
