<script setup lang="ts">
import { computed } from 'vue'
import { Button, Skeleton, type ModrinthInstalledMod } from '@/06-shared'

import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import ModrinthRow from './ModrinthRow.vue'

const props = defineProps<{
  mods: ModrinthInstalledMod[]
  updates: Record<string, string>
  installingId: string | null
  isLoading: boolean
  isOpeningFolder: boolean
  isCheckingUpdates: boolean
  isExporting: boolean
  actionError: string
  installedError: string
}>()

const emit = defineEmits<{
  'open-folder': []
  'check-updates': []
  'export-modset': []
  'import-modset': []
  'retry-installed': []
  'open-catalog': []
  update: [projectId: string]
  uninstall: [projectId: string]
}>()

const isBusyAny = computed((): boolean => props.installingId !== null)

const actionErrorTexts = computed((): string[] => {
  if (props.actionError === '' || props.actionError === props.installedError) return []
  return [props.actionError]
})
</script>

<template>
  <div class="modrinth-installed">
    <div class="modrinth-installed__head">
      <Button
        class="btn-secondary"
        :is-loading="props.isOpeningFolder"
        :is-disabled="props.isOpeningFolder || isBusyAny"
        @click="emit('open-folder')"
      >
        <span class="modrinth-installed__action-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3.5 7L9 5.5L11 8.5L18.5 8.5C19.6 8.5 20.5 9.4 20.5 10.5L20.5 17C20.5 18.1 19.6 19 18.5 19L5.5 19C4.4 19 3.5 18.1 3.5 17L3.5 7Z" />
          </svg>
        </span>
        Открыть папку модов
      </Button>
      <Button
        class="btn-secondary"
        :is-loading="props.isCheckingUpdates"
        :is-disabled="props.isCheckingUpdates || props.mods.length === 0 || isBusyAny"
        @click="emit('check-updates')"
      >
        <span class="modrinth-installed__action-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M19 8.5C18 5.8 15.4 4 12.4 4C8.3 4 5 7.1 5 11H3L6 14.5L9 11H7C7 8.1 9.4 6 12.4 6C14.5 6 16.3 7.1 17.2 8.9L19 8.5Z" />
            <path d="M5 15.5C6 18.2 8.6 20 11.6 20C15.7 20 19 16.9 19 13H21L18 9.5L15 13H17C17 15.9 14.6 18 11.6 18C9.5 18 7.7 16.9 6.8 15.1L5 15.5Z" />
          </svg>
        </span>
        Проверить обновления
      </Button>
      <Button
        class="btn-secondary"
        :is-loading="props.isExporting"
        :is-disabled="props.isExporting || props.mods.length === 0 || isBusyAny"
        @click="emit('export-modset')"
      >
        <span class="modrinth-installed__action-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 4V15" />
            <path d="M7.5 10.5L12 15L16.5 10.5" />
            <path d="M4.5 18.5H19.5" />
          </svg>
        </span>
        Сохранить набор
      </Button>
      <Button
        class="btn-secondary"
        :is-disabled="props.isExporting || isBusyAny"
        @click="emit('import-modset')"
      >
        <span class="modrinth-installed__action-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 15V4" />
            <path d="M7.5 8.5L12 4L16.5 8.5" />
            <path d="M4.5 18.5H19.5" />
          </svg>
        </span>
        Импортировать набор
      </Button>
    </div>

    <LoadErrorRow
      :message="props.installedError"
      :is-loading="props.isLoading"
      @retry="emit('retry-installed')"
    />
    <div
      v-for="text in actionErrorTexts"
      :key="text"
      class="modrinth-installed__error"
      role="alert"
    >
      {{ text }}
    </div>

    <div v-if="props.isLoading" class="modrinth-installed__list" aria-hidden="true">
      <div v-for="index in 5" :key="index" class="modrinth-row">
        <Skeleton variant="list-item" icon-shape="square" :lines="4" flat size="lg" />
      </div>
    </div>
    <div v-else-if="!props.installedError && props.mods.length === 0" class="modrinth-installed__empty">
      <span class="modrinth-installed__empty-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9.5 4.5C9.5 3.7 10.2 3 11 3H13C13.8 3 14.5 3.7 14.5 4.5V6.5C14.5 7.3 15.2 8 16 8H18C18.8 8 19.5 8.7 19.5 9.5V12H17.5C16.7 12 16 12.7 16 13.5V14.5C16 15.3 16.7 16 17.5 16H19.5V19C19.5 19.8 18.8 20.5 18 20.5H15.5V18.5C15.5 17.7 14.8 17 14 17H10C9.2 17 8.5 17.7 8.5 18.5V20.5H6C5.2 20.5 4.5 19.8 4.5 19V16H6.5C7.3 16 8 15.3 8 14.5V13.5C8 12.7 7.3 12 6.5 12H4.5V9.5C4.5 8.7 5.2 8 6 8H8C8.8 8 9.5 7.3 9.5 6.5V4.5Z" />
        </svg>
      </span>
      <h3 class="modrinth-installed__empty-title">Пока ничего не установлено</h3>
      <p class="modrinth-installed__empty-text">Найдите моды в каталоге и установите первые</p>
      <Button
        class="modrinth-installed__empty-action"
        @click.stop="emit('open-catalog')"
      >
        Открыть каталог
      </Button>
    </div>
    <div v-else-if="props.mods.length > 0" class="modrinth-installed__list">
      <ModrinthRow
        v-for="mod in props.mods"
        :key="mod.project_id"
        variant="installed"
        :icon-url="mod.icon_url"
        :title="mod.title"
        :version-text="mod.version_number"
        :update-version="props.updates[mod.project_id] ?? ''"
        :is-installed="true"
        :is-busy="props.installingId === mod.project_id"
        :is-busy-any="props.installingId !== null"
        :meta-text="mod.filename"
        @update="emit('update', mod.project_id)"
        @uninstall="emit('uninstall', mod.project_id)"
      />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.modrinth-installed {
  display: flex;
  flex-direction: column;
  gap: var(--element-gap);

  &__head {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-8);
    flex-wrap: wrap;
  }

  &__action-icon {
    display: inline-flex;
    width: var(--icon-size);
    height: var(--icon-size);

    svg {
      width: 100%;
      height: 100%;
    }
  }

  &__error {
    @include mixins.notice(error);
  }

  &__list {
    @include mixins.card-surface;

    display: flex;
    flex-direction: column;
    padding: var(--space-4) 0;
  }

  &__empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-48) var(--space-16);
    text-align: center;
  }

  &__empty-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--space-48) * 2);
    height: calc(var(--space-48) * 2);
    margin-bottom: var(--space-12);
    border-radius: var(--radius-card-lg);
    background: var(--surface-light);
    color: var(--login-text-secondary);

    svg {
      width: var(--space-48);
      height: var(--space-48);
    }
  }

  &__empty-title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__empty-text {
    @include mixins.caption-hint(left);

    font-size: var(--text-body);
    line-height: var(--leading-body);
  }

  &__empty-action {
    margin-top: var(--space-12);
  }
}
</style>
