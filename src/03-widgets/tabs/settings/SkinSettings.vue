<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import {
  Button,
  Icon,
  SegmentedControl,
  Skeleton,
  type SegmentedOption,
  type SkinModelMode,
  type UserContentItem,
} from '@/06-shared'
import { useOfflineSkinSettings } from '@/04-features'

import SettingsSection from './SettingsSection.vue'
import SkinViewer from './SkinViewer.vue'
import UserContentList from './UserContentList.vue'
import Viewer3D from './Viewer3D.vue'

const props = withDefaults(defineProps<{
  active?: boolean
}>(), { active: true })

const {
  skinUrl,
  errorMessage,
  setTextureError,
  isUploading,
  isMutating,
  isSkinLoading,
  isOffline,
  hasSkin,
  uploadedSkins,
  isListLoading,
  listError,
  loadList,
  isDragOver,
  modelMode,
  selectSkin,
  handleUpload,
  handleActivate,
  handleDelete,
  handleCopyUrl,
  resetSkin,
} = useOfflineSkinSettings({ active: (): boolean => props.active })

const modelModes: SegmentedOption<SkinModelMode>[] = [
  { value: 'classic', label: 'Классик' },
  { value: 'slim', label: 'Слим' },
]

const hasMounted = ref<boolean>(false)
const isLoading = computed((): boolean => !hasMounted.value || isSkinLoading.value)

onMounted((): void => {
  hasMounted.value = true
})

const handleActivateItem = (item: UserContentItem): Promise<void> =>
  item.id === null || item.id === undefined ? Promise.resolve() : handleActivate(item.id)
</script>

<template>
  <SettingsSection title="Скин">
    <div class="skin-settings" :class="{ 'skin-settings--drag-over': isDragOver }">
      <div v-if="isDragOver" class="skin-settings__drop-overlay">Отпустите файл</div>

      <div class="skin-settings__body">
        <div class="skin-settings__viewer">
          <div
            v-if="isLoading"
            class="skin-settings__viewer-loading"
            role="status"
          >
            <span>Загрузка скина...</span>
          </div>
          <div v-else-if="props.active" role="group" aria-label="Просмотр скина">
            <Viewer3D :empty="!hasSkin" fullscreen-label="Просмотр скина">
              <SkinViewer
                v-if="hasSkin"
                :skin-url="skinUrl"
                :slim="modelMode === 'slim'"
                @load-error="setTextureError"
              />
              <span v-else class="skin-settings__viewer-empty">Скин не выбран</span>
            </Viewer3D>
          </div>
        </div>

        <div class="skin-settings__side">
          <div v-if="isLoading" class="skin-settings__rows" aria-hidden="true">
            <Skeleton v-for="index in 3" :key="index" variant="line" height="var(--control-height-lg)" />
          </div>
          <template v-else>
            <p v-if="isOffline" class="skin-settings__notice">
              Локальный профиль: скин сохраняется на этом компьютере и применяется при запуске игры
            </p>
            <span v-if="!isOffline" class="skin-settings__list-title">Загруженные скины</span>

            <div class="skin-settings__actions">
              <Button class="btn-primary skin-settings__action" @click="selectSkin">
                <Icon type="upload" class="btn__icon" />
                Загрузить скин
              </Button>
              <Button
                v-if="!isOffline"
                class="btn-secondary skin-settings__action"
                :is-loading="isUploading"
                :is-disabled="isUploading"
                @click="handleUpload"
              >
                <Icon type="download" class="btn__icon" />
                Сохранить
              </Button>
              <Button
                class="btn-quiet skin-settings__action"
                :is-loading="isMutating"
                :is-disabled="isMutating"
                @click="resetSkin"
              >
                <Icon type="refresh" class="btn__icon" />
                Сбросить скин
              </Button>
            </div>

            <p v-if="errorMessage" class="skin-settings__error" role="alert">{{ errorMessage }}</p>

            <UserContentList
              v-if="!isOffline"
              title=""
              :show-title="false"
              :items="uploadedSkins"
              :is-loading="isListLoading"
              :error="listError"
              empty-title="Загруженных скинов пока нет"
              empty-hint="Загрузите первый скин кнопкой выше, он появится в этом списке"
              active-label="Активен"
              delete-label="Удалить скин"
              :is-mutating="isMutating"
              @activate="handleActivateItem"
              @copy="handleCopyUrl"
              @delete="handleDelete"
              @retry="loadList"
            />

            <div v-if="listError === ''" class="skin-settings__model">
              <SegmentedControl
                class="skin-settings__model-mode"
                aria-label="Модель рук"
                :options="modelModes"
                :model-value="modelMode"
                @update:model-value="modelMode = $event"
              />
              <span class="skin-settings__model-label">Модель рук</span>
            </div>
          </template>
        </div>
      </div>
    </div>
  </SettingsSection>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';
@use '@/01-app/assets/breakpoints';

.skin-settings {
  position: relative;

  &__drop-overlay {
    @include mixins.drop-overlay;
  }

  &__body {
    display: grid;
    grid-template-columns: var(--settings-column-width) minmax(0, 1fr);
    gap: var(--space-20);
    align-items: start;
  }

  &__viewer {
    width: 100%;
  }

  &__viewer-loading {
    @include mixins.subtle-card;

    display: flex;
    align-items: center;
    justify-content: center;
    height: var(--viewer-height);
    color: var(--login-text-muted);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
  }

  &__viewer-empty {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
  }

  &__side {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    min-width: 0;
  }

  &__list-title {
    font-family: var(--font-display);
    font-size: var(--text-heading-xs);
    line-height: var(--leading-heading-xs);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8);
  }

  &__rows {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  &__notice {
    @include mixins.notice(accent);

    margin: 0;
  }

  &__error {
    @include mixins.error-box;

    margin: 0;
  }

  &__model {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  &__model-mode {
    align-self: flex-start;
  }

  &__model-label {
    @include mixins.caption-hint(left);
  }

  @include breakpoints.media-under-md {
    &__body {
      grid-template-columns: minmax(0, 1fr);
    }
  }
}
</style>
