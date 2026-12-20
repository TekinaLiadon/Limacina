<script setup lang="ts">
import { Button, Input } from '@/06-shared'
import SettingsRow from './SettingsRow.vue'

const props = withDefaults(defineProps<{
  label: string
  modelValue: string
  placeholder?: string
  hint?: string
  buttonLabel?: string
}>(), {
  buttonLabel: 'Обзор',
})

const emit = defineEmits<{
  browse: []
}>()
</script>

<template>
  <SettingsRow class="path-picker" :label="props.label" :hint="props.hint ?? ''">
    <template #default="{ labelId }">
      <Input
        class="path-picker__input"
        :model-value="props.modelValue"
        :placeholder="props.placeholder ?? ''"
        disabled
        :aria-labelledby="labelId"
      />
      <Button class="btn-secondary path-picker__browse-btn" @click="emit('browse')">
        {{ props.buttonLabel }}
      </Button>
    </template>
  </SettingsRow>
</template>

<style lang="scss">
.path-picker {
  &__browse-btn {
    min-height: var(--control-height);
    white-space: nowrap;
    flex-shrink: 0;
  }
}
</style>
