<script setup lang="ts">
import { computed } from 'vue'
import type { DropdownOption } from '@/06-shared/types'
import Check from '@/06-shared/components/svg/Check.vue'
import Cross from '@/06-shared/components/svg/Cross.vue'
import SelectBase from './SelectBase.vue'

const props = withDefaults(defineProps<{
  options: DropdownOption[]
  modelValue: string[]
  width?: string
  maxVisible?: number
  disabled?: boolean
  placeholder?: string
  clearable?: boolean
  openUp?: boolean
}>(), {
  maxVisible: 3,
  disabled: false,
  placeholder: 'Не выбрано',
  clearable: false,
  openUp: false,
})

const emit = defineEmits<{
  'update:modelValue': [value: string[]]
}>()

const triggerTitle = computed((): string => {
  if (props.modelValue.length === 0) return props.placeholder
  const [first] = props.modelValue
  if (props.modelValue.length === 1 && first !== undefined) {
    const selected = props.options.find((option) => option.value === first)
    return selected?.title ?? first
  }
  return `Выбрано: ${props.modelValue.length}`
})

const isSelected = (value: string): boolean => props.modelValue.includes(value)

const toggleOption = (value: string): void => {
  emit('update:modelValue', isSelected(value)
    ? props.modelValue.filter((item) => item !== value)
    : [...props.modelValue, value])
}

const showClear = computed((): boolean => props.clearable && props.modelValue.length > 0 && !props.disabled)

const clear = (): void => {
  emit('update:modelValue', [])
}
</script>

<template>
  <SelectBase
    :options="props.options"
    :title="triggerTitle"
    :class="{
      'select-base--placeholder': props.modelValue.length === 0,
      'multi-select--clearable': showClear,
    }"
    :width="props.width"
    :max-visible="props.maxVisible"
    :disabled="props.disabled"
    :open-up="props.openUp"
    :is-selected="isSelected"
    @select="toggleOption"
  >
    <template v-if="showClear" #trigger-overlay>
      <button
        class="multi-select__clear"
        type="button"
        aria-label="Очистить"
        @click="clear"
      >
        <Cross />
      </button>
    </template>
    <template #option-leading="{ option }">
      <span
        class="multi-select__check"
        :class="{ 'multi-select__check--selected': isSelected(option.value) }"
      >
        <Check v-if="isSelected(option.value)" />
      </span>
    </template>
  </SelectBase>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.multi-select--clearable {
  --select-base-title-pad: calc(var(--icon-size) + var(--space-4) + var(--space-8));
}

.multi-select__clear {
  position: absolute;
  top: 50%;
  right: calc(var(--control-padding-x) + var(--space-2) + var(--icon-size-sm) + var(--space-2) + var(--space-8));
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: calc(var(--icon-size) + var(--space-4));
  height: calc(var(--icon-size) + var(--space-4));
  padding: 0;
  transform: translateY(-50%);

  @include mixins.ghost-button(var(--radius-badge), $hover-exclude-disabled: false);

  svg {
    width: calc(var(--icon-size-sm) + var(--space-2));
    height: calc(var(--icon-size-sm) + var(--space-2));
  }
}

.multi-select__check {
  @include mixins.checkbox-box;

  svg {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
  }
}

.multi-select__check--selected {
  background: var(--login-accent);
}
</style>
