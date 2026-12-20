<script setup lang="ts">
import { ref } from 'vue'
import { PopupShell } from '@/06-shared'
import { DEFAULT_VIEWER_MIN_ZOOM, provideViewerControls } from './viewerControls'
import ViewerFrame from './ViewerFrame.vue'
import ViewerToolbar from './ViewerToolbar.vue'

const props = withDefaults(defineProps<{
  minZoom?: number
  defaultYaw?: number
  fullscreenLabel?: string
  empty?: boolean
}>(), {
  minZoom: DEFAULT_VIEWER_MIN_ZOOM,
  defaultYaw: 0,
  fullscreenLabel: 'Просмотр 3D-модели',
  empty: false,
})

provideViewerControls((): number => props.minZoom, props.defaultYaw)

const isFullscreen = defineModel<boolean>('fullscreen', { default: false })

const stageTarget = ref<HTMLDivElement | null>(null)
const bottomTarget = ref<HTMLDivElement | null>(null)

const toggleFullscreen = (): void => {
  isFullscreen.value = !isFullscreen.value
}

const closeFullscreen = (): void => {
  isFullscreen.value = false
}
</script>

<template>
  <PopupShell
    :visible="isFullscreen"
    persistent
    :aria-label="fullscreenLabel"
    panel-class="viewer-3d-fullscreen__content"
    overlay-class="viewer-3d-fullscreen__overlay"
    @close="closeFullscreen"
  >
    <div class="viewer-3d-fullscreen__body">
      <div class="viewer-3d-fullscreen__scene">
        <div ref="stageTarget" class="viewer-3d-fullscreen__stage" />
        <ViewerToolbar fullscreen @toggle-fullscreen="closeFullscreen" />
      </div>
    </div>
    <div ref="bottomTarget" class="viewer-3d-fullscreen__bottom" />
  </PopupShell>

  <ViewerFrame :empty="props.empty" @toggle-fullscreen="toggleFullscreen">
    <Teleport :to="stageTarget" :disabled="!isFullscreen">
      <slot />
    </Teleport>
    <template #bottom>
      <Teleport :to="bottomTarget" :disabled="!isFullscreen">
        <slot name="bottom" />
      </Teleport>
    </template>
  </ViewerFrame>
</template>

<style lang="scss">
.viewer-3d-fullscreen__overlay {
  z-index: var(--z-viewer-fullscreen);
}

.viewer-3d-fullscreen__content {
  display: flex;
  flex-direction: column;
  gap: var(--space-8);
  width: calc(100vw - var(--space-48));
  max-width: var(--viewer-fullscreen-max-width);
  height: calc(100vh - var(--space-48));
}

.viewer-3d-fullscreen__body {
  display: flex;
  flex-direction: column;
  gap: var(--space-8);
  flex: 1;
  min-height: 0;
}

.viewer-3d-fullscreen__scene {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: var(--space-8);
  flex: 1;
  min-width: 0;
  min-height: 0;
}

.viewer-3d-fullscreen__bottom {
  flex-shrink: 0;
}

.viewer-3d-fullscreen__stage {
  flex: 1;
  min-height: 0;

  .figura-viewer,
  .figura-viewer__stage,
  .skin-viewer__canvas,
  .cpm-viewer__canvas,
  .figura-viewer__canvas {
    height: 100%;
  }
}
</style>
