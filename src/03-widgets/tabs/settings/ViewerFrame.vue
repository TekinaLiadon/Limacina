<script setup lang="ts">
import ViewerToolbar from './ViewerToolbar.vue'

withDefaults(defineProps<{
  fullscreen?: boolean
  empty?: boolean
}>(), {
  fullscreen: false,
  empty: false,
})

const emit = defineEmits<{
  'toggle-fullscreen': []
}>()
</script>

<template>
  <div class="viewer-3d" :class="{ 'viewer-3d--empty': empty }">
    <div class="viewer-3d__stage">
      <slot />
    </div>
    <ViewerToolbar v-if="!empty" :fullscreen="fullscreen ?? false" @toggle-fullscreen="emit('toggle-fullscreen')" />
  </div>
  <slot name="bottom" />
</template>

<style lang="scss">
@use './viewerPanel';

.viewer-3d {
  @include viewerPanel.viewer-frame;

  &__stage {
    position: relative;
    width: 100%;
    height: 100%;
  }

  &--empty &__stage {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-16);
    text-align: center;
  }
}
</style>
