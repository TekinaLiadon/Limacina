<script setup lang="ts">
import { useId } from 'vue'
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

const mcVersionLabelId = useId()
const loaderLabelId = useId()
const loaderVersionLabelId = useId()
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

      <div class="offline-profile__field">
        <span :id="mcVersionLabelId" class="offline-profile__label">Версия Minecraft</span>
        <Dropdown
          :aria-labelledby="mcVersionLabelId"
          :options="mcVersionOptions"
          :model-value="form.mcVersion"
          @update:model-value="emit('update:form', { ...form, mcVersion: $event })"
          :max-visible="6"
          :disabled="isLoadingMcVersions || mcVersionOptions.length === 0"
        />
        <p
          v-if="mcVersionsError"
          class="offline-profile__error"
          role="status"
          aria-live="polite"
        >{{ mcVersionsError }}</p>
      </div>

      <Checkbox
        class="offline-profile__snapshots"
        :model-value="form.includeSnapshots"
        @update:model-value="emit('update:form', { ...form, includeSnapshots: $event })"
        label="Показывать снапшоты"
      />

      <div class="offline-profile__field">
        <span :id="loaderLabelId" class="offline-profile__label">Загрузчик модов</span>
        <Dropdown
          :aria-labelledby="loaderLabelId"
          :options="loaderOptions"
          :model-value="form.modLoader"
          @update:model-value="emit('update:form', { ...form, modLoader: $event as OfflineForm['modLoader'] })"
          :max-visible="4"
        />
      </div>

      <div v-if="needsLoaderVersion" class="offline-profile__field">
        <span :id="loaderVersionLabelId" class="offline-profile__label">Версия загрузчика</span>
        <Dropdown
          :aria-labelledby="loaderVersionLabelId"
          :options="loaderVersionOptions"
          :model-value="form.loaderVersion"
          @update:model-value="emit('update:form', { ...form, loaderVersion: $event })"
          :max-visible="6"
          :disabled="isLoadingLoaderVersions || loaderVersionOptions.length === 0"
        />
        <p
          v-if="loaderVersionsError"
          class="offline-profile__error"
          role="status"
          aria-live="polite"
        >{{ loaderVersionsError }}</p>
      </div>
    </div>
  </ProfileFormShell>
</template>

<style lang="scss">
.offline-profile {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);

  &__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  &__label {
    font-size: var(--text-button);
    line-height: var(--leading-button);
    font-weight: var(--weight-medium);
    color: var(--login-text-secondary);
    text-align: left;
  }

  &__error {
    margin: 0;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--error);
    text-align: left;
    overflow-wrap: anywhere;
  }

  &__snapshots {
    align-self: flex-start;
  }
}
</style>
