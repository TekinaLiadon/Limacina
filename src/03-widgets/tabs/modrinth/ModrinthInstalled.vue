<script setup lang="ts">
import { computed } from 'vue'
import { Button, Icon, Skeleton, type ModrinthInstalledMod } from '@/06-shared'

import EmptyState from '@/03-widgets/common/EmptyState.vue'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import ModrinthRow from './ModrinthRow.vue'

const props = defineProps<{
  mods: ModrinthInstalledMod[]
  updates: Record<string, string>
  installingId: string | null
  isLoading: boolean
  isCheckingUpdates: boolean
  isExporting: boolean
  actionError: string
  installedError: string
}>()

const emit = defineEmits<{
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
        :is-loading="props.isCheckingUpdates"
        :is-disabled="props.isCheckingUpdates || props.mods.length === 0 || isBusyAny"
        @click="emit('check-updates')"
      >
        <Icon type="refresh" class="btn__icon" />
        Проверить обновления
      </Button>
      <Button
        class="btn-secondary"
        :is-loading="props.isExporting"
        :is-disabled="props.isExporting || props.mods.length === 0 || isBusyAny"
        @click="emit('export-modset')"
      >
        <Icon type="download" class="btn__icon" />
        Сохранить набор
      </Button>
      <Button
        class="btn-secondary"
        :is-disabled="props.isExporting || isBusyAny"
        @click="emit('import-modset')"
      >
        <Icon type="upload" class="btn__icon" />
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
    <EmptyState
      v-else-if="!props.installedError && props.mods.length === 0"
      title="Пока ничего не установлено"
      text="Найдите моды в каталоге и установите первые"
    >
      <template #icon>
        <Icon type="puzzle" />
      </template>
      <Button @click.stop="emit('open-catalog')">
        Открыть каталог
      </Button>
    </EmptyState>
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

  &__error {
    @include mixins.notice(error);
  }

  &__list {
    @include mixins.card-surface;

    display: flex;
    flex-direction: column;
    padding: var(--space-4) 0;
  }
}
</style>
