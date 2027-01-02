<script setup lang="ts">
import { Checkbox, Dropdown, Input, type DropdownOption } from '@/06-shared'
import ProfileFormShell from './ProfileFormShell.vue'
import type { OfflineProfileForm as OfflineForm } from '@/05-entities'

defineProps<{
  form: OfflineForm
  mcVersionOptions: DropdownOption[]
  loaderOptions: DropdownOption[]
  loaderVersionOptions: DropdownOption[]
  needsLoaderVersion: boolean
  isLoadingMcVersions: boolean
  isLoadingLoaderVersions: boolean
  mcVersionsError: string
  loaderVersionsError: string
  isSubmitting: boolean
  isValid: boolean
  errorMessage: string
  canGoBack: boolean
}>()

const emit = defineEmits<{
  'update:form': [value: OfflineForm]
  submit: []
  back: []
}>()
</script>

<template>
  <ProfileFormShell
    title="Одиночная игра"
    subtitle="Локальный профиль: сервер не используется, файлы не синхронизируются"
    submit-label="Создать профиль"
    :is-submitting="isSubmitting"
    :is-valid="isValid"
    :error-message="errorMessage"
    :can-go-back="canGoBack"
    @submit="emit('submit')"
    @back="emit('back')"
  >
    <div class="offline-profile">
      <Input
        :model-value="form.name"
        @update:model-value="emit('update:form', { ...form, name: $event })"
        label="Название профиля"
        placeholder="Например, Sandbox"
      />

      <Dropdown
        label="Версия Minecraft"
        :options="mcVersionOptions"
        :model-value="form.mcVersion"
        @update:model-value="emit('update:form', { ...form, mcVersion: $event })"
        :max-visible="6"
        :disabled="isLoadingMcVersions || mcVersionOptions.length === 0"
        :hint="mcVersionsError"
        :invalid="mcVersionsError !== ''"
      />

      <Checkbox
        class="offline-profile__snapshots"
        :model-value="form.includeSnapshots"
        @update:model-value="emit('update:form', { ...form, includeSnapshots: $event })"
        label="Показывать снапшоты"
      />

      <Dropdown
        label="Загрузчик модов"
        :options="loaderOptions"
        :model-value="form.modLoader"
        @update:model-value="emit('update:form', { ...form, modLoader: $event as OfflineForm['modLoader'] })"
        :max-visible="4"
      />

      <Dropdown
        v-if="needsLoaderVersion"
        label="Версия загрузчика"
        :options="loaderVersionOptions"
        :model-value="form.loaderVersion"
        @update:model-value="emit('update:form', { ...form, loaderVersion: $event })"
        :max-visible="6"
        :disabled="isLoadingLoaderVersions || loaderVersionOptions.length === 0"
        :hint="loaderVersionsError"
        :invalid="loaderVersionsError !== ''"
      />
    </div>
  </ProfileFormShell>
</template>

<style lang="scss">
.offline-profile {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);

  &__snapshots {
    align-self: flex-start;
  }
}
</style>
