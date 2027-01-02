<script setup lang="ts" generic="K extends string">
import { computed } from 'vue'
import Tooltip from './Tooltip.vue'
import type { SegmentedOption } from '@/06-shared/types'
import { useRovingTabs, type RovingTabItem } from '@/06-shared/utils/useRovingTabs'
import { randomId } from '@/06-shared/utils/utils'

const props = withDefaults(defineProps<{
  options: readonly SegmentedOption<K>[]
  modelValue: K
  semantics?: 'tabs' | 'pressed'
  activation?: 'automatic' | 'manual'
  ariaLabel?: string
  ariaLabelledby?: string
  panelId?: string
  idPrefix?: string
  disabled?: boolean
  variant?: 'default' | 'compact' | 'icons' | 'plain'
  stretch?: boolean
}>(), {
  semantics: 'pressed',
  activation: 'automatic',
  disabled: false,
  variant: 'default',
  stretch: false,
})

const emit = defineEmits<{
  'update:modelValue': [value: K]
}>()

defineSlots<{
  default?(props: { option: SegmentedOption<K>; isActive: boolean }): unknown
}>()

const uid = randomId()

const optionId = (key: K): string => (props.idPrefix ? `${props.idPrefix}-${key}` : `segmented-${uid}-${key}`)

const isActive = (option: SegmentedOption<K>): boolean => option.value === props.modelValue
const isDisabled = (option: SegmentedOption<K>): boolean => props.disabled || (option.disabled ?? false)

const tabStopIndex = computed((): number => {
  const selected = props.options.findIndex((option) => isActive(option) && !isDisabled(option))
  if (selected !== -1) return selected
  return props.options.findIndex((option) => !isDisabled(option))
})

const tabIndex = (option: SegmentedOption<K>): number | undefined => {
  if (props.semantics !== 'tabs') return undefined
  return props.options.indexOf(option) === tabStopIndex.value ? 0 : -1
}

const select = (value: K): void => {
  const option = props.options.find((candidate) => candidate.value === value)
  if (!option || isDisabled(option) || value === props.modelValue) return
  emit('update:modelValue', value)
}

const { handleKeydown } = useRovingTabs<K>({
  tabs: (): RovingTabItem<K>[] => props.options.map((option) => ({
    key: option.value,
    isAvailable: !isDisabled(option),
  })),
  isActive: (key: K): boolean => key === props.modelValue,
  tabId: optionId,
  select: (key: K): void => {
    if (props.activation === 'automatic') select(key)
  },
})

const handleSegmentKeydown = (event: KeyboardEvent): void => {
  if (props.semantics === 'tabs') handleKeydown(event)
}
</script>

<template>
  <div
    class="segmented"
    :class="{
      'segmented--compact': props.variant === 'compact',
      'segmented--icons': props.variant === 'icons',
      'segmented--plain': props.variant === 'plain',
      'segmented--stretch': props.stretch,
    }"
    :role="props.semantics === 'tabs' ? 'tablist' : 'group'"
    :aria-label="props.ariaLabel"
    :aria-labelledby="props.ariaLabelledby"
    @keydown="handleSegmentKeydown"
  >
    <Tooltip
      v-for="option in props.options"
      :key="option.value"
      class="segmented__option"
      :content="option.tooltip ?? ''"
      :disabled="option.tooltip === undefined"
    >
      <button
        :id="optionId(option.value)"
        type="button"
        class="segmented__item"
        :class="{ 'segmented__item--active': isActive(option) }"
        :role="props.semantics === 'tabs' ? 'tab' : undefined"
        :aria-selected="props.semantics === 'tabs' ? isActive(option) : undefined"
        :aria-pressed="props.semantics === 'pressed' ? isActive(option) : undefined"
        :aria-controls="props.semantics === 'tabs' ? props.panelId : undefined"
        :aria-label="option.ariaLabel"
        :tabindex="tabIndex(option)"
        :disabled="isDisabled(option)"
        @click="select(option.value)"
      >
        <slot :option="option" :is-active="isActive(option)">
          {{ option.label }}
          <span v-if="option.count !== undefined" class="segmented__count">{{ option.count }}</span>
        </slot>
      </button>
    </Tooltip>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.segmented {
  @include mixins.segmented;

  &__option {
    min-width: 0;
  }

  &__item {
    @include mixins.segmented-item;

    font-family: inherit;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  &__count {
    @include mixins.badge-count;
  }

  &__count--accent {
    @include mixins.badge-count($tone: accent);

    font-weight: var(--weight-medium);
  }

  &__item--active &__count:not(.segmented__count--accent) {
    background: var(--surface-light);
    color: var(--login-text-primary);
  }

  &--compact &__item {
    padding: var(--space-4) var(--space-16);
  }

  &--plain {
    gap: var(--space-4);
    padding: 0;
    border-radius: 0;
    background: transparent;
    box-shadow: none;

    .segmented__item {
      width: var(--control-height-sm);
      min-width: var(--control-height-sm);
      height: var(--control-height-sm);
      min-height: var(--control-height-sm);
      padding: 0;
      border-radius: var(--radius-card-lg);
      background: transparent;

      &:hover:not(:disabled, .segmented__item--active) {
        background: transparent;
      }

      &.segmented__item--active {
        background: var(--surface-light);
        box-shadow: none;
      }
    }
  }

  &--icons &__item {
    width: var(--control-height-sm);
    min-width: var(--control-height-sm);
    height: var(--control-height-sm);
    padding: 0;
    gap: 0;
    border-radius: var(--radius-circle);

    .icon {
      width: var(--icon-size-md);
      height: var(--icon-size-md);
    }
  }

  &--stretch {
    &__option {
      flex: 1 1 0;
    }

    &__item {
      flex: 1;
      min-width: 0;
    }
  }
}
</style>
