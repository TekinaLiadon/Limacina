<script setup lang="ts">
import Check from '@/06-shared/components/svg/Check.vue'

defineProps<{
  modelValue: boolean
  label?: string
  disabled?: boolean
  ariaLabelledby?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
}>()
</script>

<template>
  <label
    class="checkbox"
    :class="{ 'checkbox--disabled': disabled }"
  >
    <input
      type="checkbox"
      class="checkbox__input"
      :checked="modelValue"
      :disabled="disabled"
      :aria-labelledby="ariaLabelledby"
      @change="emit('update:modelValue', ($event.target as HTMLInputElement).checked)"
    />
    <span class="checkbox__box">
      <Check v-if="modelValue" />
    </span>
    <span v-if="label" class="checkbox__label">{{ label }}</span>
  </label>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.checkbox {
  display: inline-flex;
  align-items: center;
  gap: var(--space-8);
  cursor: pointer;
  user-select: none;
  position: relative;

  &--disabled {
    opacity: 0.5;
    pointer-events: none;
  }

  &__input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  &__box {
    @include mixins.checkbox-box;

    margin-top: 1px;

    .checkbox__input:checked + & {
      background: var(--login-accent);
      box-shadow: inset 0 -1px 0 var(--overlay);
    }

    .checkbox__input:focus-visible + & {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }

    .checkbox:hover .checkbox__input:not(:checked) + & {
      box-shadow: inset 0 0 0 1px var(--border-strong);
    }

    .checkbox:active .checkbox__input:not(:checked) + & {
      background: var(--surface-active);
    }
  }

  &__label {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-secondary);
  }
}
</style>
