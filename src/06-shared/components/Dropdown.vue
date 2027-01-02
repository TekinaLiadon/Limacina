<script setup lang="ts">
import { computed, ref, useAttrs } from 'vue'
import type { DropdownOption } from '@/06-shared/types'
import { randomId } from '@/06-shared/utils/utils'
import SelectBase from './SelectBase.vue'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{
  options: DropdownOption[]
  modelValue: string
  width?: string
  maxVisible?: number
  disabled?: boolean
  openUp?: boolean
  label?: string
  hint?: string
  invalid?: boolean
  ariaLabelledby?: string
}>(), {
  maxVisible: 3,
  disabled: false,
  openUp: false,
})

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const attrs = useAttrs()
const labelId = randomId()
const hintId = randomId()
const baseRef = ref<InstanceType<typeof SelectBase> | null>(null)

const baseAttrs = computed((): Record<string, unknown> => {
  const { class: _class, ...rest } = attrs
  return rest
})

const labelledBy = computed((): string | undefined => (props.label ? labelId : props.ariaLabelledby))

const hasField = computed((): boolean => Boolean(props.label || props.hint))

const selectedTitle = computed((): string => {
  const selected = props.options.find((option) => option.value === props.modelValue)
  return selected?.title ?? props.modelValue
})

const isSelected = (value: string): boolean => value === props.modelValue

const handleSelect = (value: string): void => {
  emit('update:modelValue', value)
  baseRef.value?.close()
}
</script>

<template>
  <div
    class="dropdown"
    :class="{
      'dropdown--invalid': props.invalid,
      'dropdown--bare': !hasField,
      'dropdown--labeled': Boolean(props.label),
    }"
  >
    <div class="dropdown__field">
      <label v-if="props.label" :id="labelId" class="dropdown__label">{{ props.label }}</label>
      <SelectBase
        ref="baseRef"
        v-bind="baseAttrs"
        :class="attrs.class"
        :options="props.options"
        :title="selectedTitle"
        :width="props.width"
        :max-visible="props.maxVisible"
        :disabled="props.disabled"
        :open-up="props.openUp"
        :invalid="props.invalid"
        :aria-describedby="props.hint ? hintId : undefined"
        :is-selected="isSelected"
        :aria-labelledby="labelledBy"
        @select="handleSelect"
      >
        <template #trailing>
          <slot name="trailing" />
        </template>
      </SelectBase>
    </div>
    <p v-if="props.hint" :id="hintId" class="dropdown__hint" :class="{ 'dropdown__hint--error': props.invalid }">
      {{ props.hint }}
    </p>
  </div>
</template>

<style lang="scss">
.dropdown {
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

    .dropdown__label {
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

  &--labeled > &__field .dropdown__label {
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
</style>
