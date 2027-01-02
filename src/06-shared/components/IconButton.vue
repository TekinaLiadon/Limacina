<script setup lang="ts">
import { computed, useAttrs } from 'vue'
import type { IconType } from '@/06-shared/types'
import Icon from './Icon.vue'
import Tooltip from './Tooltip.vue'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{
  label: string
  icon?: IconType
  size?: 24 | 32 | 36
  disabled?: boolean
  tooltip?: string
}>(), {
  size: 32,
  disabled: false,
})

const emit = defineEmits<{
  click: []
}>()

const attrs = useAttrs()

const tooltipContent = computed((): string => props.tooltip ?? props.label)
</script>

<template>
  <Tooltip class="icon-button__wrap" :content="tooltipContent" :disabled="tooltipContent.trim() === ''">
    <button
      v-bind="attrs"
      type="button"
      class="icon-button"
      :class="`icon-button--${props.size}`"
      :aria-label="props.label"
      :disabled="props.disabled"
      @click="emit('click')"
    >
      <Icon v-if="props.icon !== undefined" :type="props.icon" />
      <slot v-else />
    </button>
  </Tooltip>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.icon-button__wrap {
  flex-shrink: 0;
}

.icon-button {
  @include mixins.tool-button;

  flex-shrink: 0;

  &--24 {
    width: var(--space-24);
    height: var(--space-24);

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &--32 {
    width: var(--control-height-sm);
    height: var(--control-height-sm);

    svg {
      width: var(--icon-size-md);
      height: var(--icon-size-md);
    }
  }

  &--36 {
    width: calc(var(--control-height) - var(--space-4));
    height: calc(var(--control-height) - var(--space-4));

    svg {
      width: var(--icon-size);
      height: var(--icon-size);
    }
  }

  &[aria-pressed='true'] {
    background: var(--accent-active-bg);
    color: var(--accent-text);
    box-shadow: var(--elevation-inset);
  }
}
</style>
