<script setup lang="ts">
import { Dropdown, type DropdownOption } from '@/06-shared'

defineProps<{
  label: string
  options: DropdownOption[]
  modelValue: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()
</script>

<template>
  <Dropdown
    class="game-dropdown-field"
    :label="label"
    :options="options"
    :model-value="modelValue"
    @update:model-value="emit('update:modelValue', $event)"
  />
</template>

<style lang="scss">
.game-dropdown-field {
  min-width: var(--settings-control-min-width);
}
</style>
