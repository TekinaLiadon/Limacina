<script setup lang="ts">
import { Skeleton } from '@/06-shared'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import SettingsPageHeader from './SettingsPageHeader.vue'
import SettingsSaveBar from './SettingsSaveBar.vue'

const props = withDefaults(defineProps<{
  isLoading: boolean
  loadError: string
  isSaving: boolean
  isDirty: boolean
  title?: string
  subtitle?: string
}>(), {
  title: '',
  subtitle: '',
})

const emit = defineEmits<{
  retry: []
  save: []
}>()
</script>

<template>
  <div class="settings-page-shell">
    <SettingsPageHeader :title="props.title" :subtitle="props.subtitle">
      <template v-if="$slots.actions" #actions>
        <slot name="actions" />
      </template>
    </SettingsPageHeader>

    <LoadErrorRow :message="props.loadError" :is-loading="props.isLoading" @retry="emit('retry')" />

    <slot name="head" />

    <div v-if="props.isLoading && !$slots.loading" class="settings-page-shell__loading" aria-hidden="true">
      <Skeleton v-for="index in 9" :key="index" variant="line" height="var(--control-height)" />
    </div>
    <slot v-else-if="props.isLoading" name="loading" />
    <template v-else>
      <slot />
    </template>

    <div v-if="$slots['save-extra']" class="settings-page-shell__save-extra">
      <slot name="save-extra" />
    </div>

    <SettingsSaveBar
      :is-saving="props.isSaving"
      :is-loading="props.isLoading"
      :is-dirty="props.isDirty"
      :is-blocked="props.loadError !== ''"
      @save="emit('save')"
    />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.settings-page-shell {
  display: flex;
  flex-direction: column;
  gap: var(--space-16);

  > .settings-page-header {
    margin-bottom: calc(var(--space-4) + var(--space-2));
  }

  &__loading {
    @include mixins.settings-fields-grid;
  }

  &__save-extra {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    flex-wrap: wrap;
  }
}
</style>
