<script setup lang="ts">
import { computed, useAttrs } from 'vue'
import type { DropdownOption } from '@/06-shared/types'
import { randomId } from '@/06-shared/utils/utils'
import Check from '@/06-shared/components/svg/Check.vue'
import Cross from '@/06-shared/components/svg/Cross.vue'
import SelectBase from './SelectBase.vue'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{
  options: DropdownOption[]
  modelValue: string[]
  width?: string
  maxVisible?: number
  disabled?: boolean
  placeholder?: string
  clearable?: boolean
  openUp?: boolean
  label?: string
  hint?: string
  invalid?: boolean
  ariaLabelledby?: string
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

const attrs = useAttrs()
const labelId = randomId()
const hintId = randomId()

const baseAttrs = computed((): Record<string, unknown> => {
  const { class: _class, ...rest } = attrs
  return rest
})

const labelledBy = computed((): string | undefined => (props.label ? labelId : props.ariaLabelledby))

const hasField = computed((): boolean => Boolean(props.label || props.hint))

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
  <div
    class="multi-select"
    :class="{
      'multi-select--invalid': props.invalid,
      'multi-select--bare': !hasField,
      'multi-select--labeled': Boolean(props.label),
    }"
  >
    <div class="multi-select__field">
      <label v-if="props.label" :id="labelId" class="multi-select__label">{{ props.label }}</label>
      <SelectBase
        v-bind="baseAttrs"
        :options="props.options"
        :title="triggerTitle"
        :class="[
          attrs.class,
          {
            'select-base--placeholder': props.modelValue.length === 0,
            'multi-select--clearable': showClear,
          },
        ]"
        :width="props.width"
        :max-visible="props.maxVisible"
        :disabled="props.disabled"
        :open-up="props.openUp"
        :invalid="props.invalid"
        :aria-describedby="props.hint ? hintId : undefined"
        :is-selected="isSelected"
        :aria-labelledby="labelledBy"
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
    </div>
    <p v-if="props.hint" :id="hintId" class="multi-select__hint" :class="{ 'multi-select__hint--error': props.invalid }">
      {{ props.hint }}
    </p>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.multi-select {
  &--bare {
    display: contents;
  }

  &--bare > &__field {
    display: contents;
  }

  &__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);

    .multi-select__label {
      display: block;
      font-size: var(--text-button);
      line-height: var(--leading-button);
      font-weight: var(--weight-medium);
      color: var(--login-text-secondary);
      text-align: left;
    }
  }

  &--labeled > &__field {
    flex-flow: row wrap;
    align-items: center;
  }

  &--labeled > &__field .multi-select__label {
    flex: 0 0 auto;
  }

  &--labeled > &__field .select-base {
    flex: 1 1 300px;
    min-width: min(300px, 100%);
  }

  &__hint {
    margin: 0;
    margin-top: calc(var(--space-8) - var(--space-2));
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);

    &--error {
      color: var(--error);
    }
  }
}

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
