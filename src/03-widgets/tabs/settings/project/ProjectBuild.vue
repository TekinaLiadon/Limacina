<script setup lang="ts">
import { Button, Checkbox, Input, type ModLoaderKind } from '@/06-shared'
import { LOADER_LABELS } from '@/05-entities'
import SettingsSection from '../SettingsSection.vue'
import SettingsRow from '../SettingsRow.vue'
import SettingsInfoRow from '../SettingsInfoRow.vue'

defineProps<{
  mcVersion: string
  modLoader: ModLoaderKind
  loaderVersion: string
  autoJoinServer: boolean
  isRefreshing: boolean
  isSaving: boolean
}>()

const emit = defineEmits<{
  'update:loaderVersion': [value: string]
  'update:autoJoinServer': [value: boolean]
  refresh: []
}>()
</script>

<template>
  <SettingsSection title="Сборка" storage-key="project-build">
    <SettingsInfoRow label="Версия Minecraft" :value="mcVersion" />
    <SettingsInfoRow label="Загрузчик модов" :value="LOADER_LABELS[modLoader]" />

    <SettingsRow label="Версия загрузчика">
      <template #default="{ labelId }">
        <Input
          :model-value="loaderVersion"
          placeholder="Не указана"
          :aria-labelledby="labelId"
          @update:model-value="emit('update:loaderVersion', $event)"
        />
      </template>
    </SettingsRow>

    <SettingsRow label="Списки версий" hint="Версии Minecraft и загрузчиков">
      <Button
        class="btn-secondary project-build__refresh-btn"
        :is-loading="isRefreshing"
        :is-disabled="isRefreshing || isSaving"
        @click="emit('refresh')"
      >
        Обновить списки версий
      </Button>
    </SettingsRow>

    <SettingsRow label="Автозаход на сервер при запуске">
      <template #default="{ labelId }">
        <Checkbox
          class="project-build__switch"
          :model-value="autoJoinServer"
          :aria-labelledby="labelId"
          @update:model-value="emit('update:autoJoinServer', $event)"
        />
      </template>
    </SettingsRow>
  </SettingsSection>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.project-build {
  &__refresh-btn {
    flex: 0 0 auto;
    margin-left: auto;
    white-space: nowrap;
  }

  &__switch {
    width: 100%;
    justify-content: flex-end;

    @include breakpoints.media-under-sm {
      justify-content: flex-start;
    }
  }
}

.settings-row__field > .project-build__refresh-btn {
  flex: 0 0 auto;
  margin-left: auto;
}
</style>
