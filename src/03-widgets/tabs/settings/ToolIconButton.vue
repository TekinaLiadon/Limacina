<script setup lang="ts">
import { useAttrs } from 'vue'
import { Icon, Tooltip, type IconType } from '@/06-shared'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{
  label: string
  icon?: IconType
  size?: 32 | 36
  disabled?: boolean
}>(), {
  disabled: false,
})

const emit = defineEmits<{
  click: []
}>()

const attrs = useAttrs()
</script>

<template>
  <Tooltip class="tool-icon-button__wrap" :content="props.label">
    <button
      v-bind="attrs"
      type="button"
      class="tool-icon-button"
      :class="props.size === undefined ? null : `tool-icon-button--${props.size}`"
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
@use './viewerPanel';

.tool-icon-button__wrap {
  flex-shrink: 0;
}

.tool-icon-button {
  @include mixins.tool-button;

  flex-shrink: 0;

  &--32 {
    @include viewerPanel.viewer-panel-button-32;
  }

  &--36 {
    @include viewerPanel.viewer-panel-button-36;
  }
}
</style>
