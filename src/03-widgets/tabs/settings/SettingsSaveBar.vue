<script setup lang="ts">
import { Button } from '@/06-shared'

const props = withDefaults(defineProps<{
  isSaving: boolean
  isDirty: boolean
  isBlocked?: boolean
  isLoading?: boolean
}>(), {
  isBlocked: false,
  isLoading: false,
})

const emit = defineEmits<{
  save: []
}>()

const handleSave = (): void => {
  if (props.isSaving || props.isLoading || props.isBlocked) return
  emit('save')
}
</script>

<template>
  <div v-if="props.isDirty" class="settings-save-bar">
    <p class="settings-save-bar__text">Есть несохранённые изменения</p>
    <Button
      class="btn-lg settings-save-bar__btn"
      :is-loading="props.isSaving || props.isLoading"
      :is-disabled="props.isSaving || props.isLoading || props.isBlocked"
      @click="handleSave"
    >
      Сохранить
    </Button>
  </div>
</template>

<style lang="scss">
.settings-save-bar {
  position: sticky;
  bottom: var(--space-16);
  z-index: var(--z-sticky);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-12);
  margin: auto 0 0;
  width: 100%;
  height: var(--settings-save-bar-height);
  padding: 0 var(--space-16) 0 var(--space-24);
  background: var(--surface-card);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-card-lg);
  box-shadow: var(--elevation-raised);

  &__text {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-secondary);
  }

  &__btn {
    min-width: var(--settings-save-btn-min-width);
    flex-shrink: 0;
  }
}
</style>
