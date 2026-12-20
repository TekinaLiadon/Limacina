<script setup lang="ts">
import { computed } from 'vue'
import { Tooltip } from '@/06-shared'
import { ELEVATION_MAX, ELEVATION_MIN, MIN_ZOOM_PERCENT, useViewerControls, zoomPercent } from './viewerControls'
import ToolIconButton from './ToolIconButton.vue'

const props = withDefaults(defineProps<{
  fullscreen?: boolean
}>(), {
  fullscreen: false,
})

const emit = defineEmits<{
  'toggle-fullscreen': []
}>()

const controls = useViewerControls()

const percent = computed((): number => zoomPercent(controls.fitDistance.value, controls.zoomLevel.value))

const canZoomIn = computed((): boolean => controls.zoomLevel.value > controls.minZoom)
const canZoomOut = computed((): boolean => percent.value > MIN_ZOOM_PERCENT)
const canRotateUp = computed((): boolean => controls.rotationX.value < ELEVATION_MAX)
const canRotateDown = computed((): boolean => controls.rotationX.value > ELEVATION_MIN)

const fullscreenLabel = computed((): string =>
  props.fullscreen ? 'Свернуть просмотр' : 'Развернуть на весь экран',
)

const toggleAutoRotate = (): void => {
  controls.autoRotate.value = !controls.autoRotate.value
}
</script>

<template>
  <div class="viewer-3d__pill">
    <ToolIconButton
      class="viewer-3d__pill-button"
      :size="32"
      label="Отдалить"
      icon="minus"
      :disabled="!canZoomOut"
      @click="controls.zoomOut"
    />
    <Tooltip content="Сбросить масштаб">
      <button
        type="button"
        class="viewer-3d__pill-button viewer-3d__pill-button--percent"
        aria-label="Сбросить масштаб"
        @click="controls.resetZoom"
      >
        {{ percent }}%
      </button>
    </Tooltip>
    <ToolIconButton
      class="viewer-3d__pill-button"
      :size="32"
      label="Приблизить"
      icon="plus"
      :disabled="!canZoomIn"
      @click="controls.zoomIn"
    />
  </div>

  <div class="viewer-3d__panel" role="toolbar" aria-label="Управление просмотром">
    <ToolIconButton
      class="viewer-3d__panel-button"
      :size="36"
      label="Повернуть влево"
      icon="rotate-left"
      @click="controls.rotateLeft"
    />
    <ToolIconButton
      class="viewer-3d__panel-button"
      :size="36"
      label="Повернуть вправо"
      icon="rotate-right"
      @click="controls.rotateRight"
    />
    <ToolIconButton
      class="viewer-3d__panel-button"
      :size="36"
      label="Повернуть вверх"
      icon="rotate-up"
      :disabled="!canRotateUp"
      @click="controls.rotateUp"
    />
    <ToolIconButton
      class="viewer-3d__panel-button"
      :size="36"
      label="Повернуть вниз"
      icon="rotate-down"
      :disabled="!canRotateDown"
      @click="controls.rotateDown"
    />
    <ToolIconButton
      class="viewer-3d__panel-button"
      :class="{ 'tool-icon-button--active': controls.autoRotate.value }"
      :size="36"
      label="Автоповорот"
      icon="auto-rotate"
      :aria-pressed="controls.autoRotate.value"
      @click="toggleAutoRotate"
    />
    <ToolIconButton
      class="viewer-3d__panel-button"
      :size="36"
      label="Сбросить вид"
      icon="reset-view"
      @click="controls.resetView"
    />
    <ToolIconButton
      class="viewer-3d__panel-button"
      :size="36"
      :label="fullscreenLabel"
      :icon="fullscreen ? 'collapse' : 'fullscreen'"
      @click="emit('toggle-fullscreen')"
    />
  </div>
</template>

<style lang="scss">
@use './viewerPanel';

.viewer-3d__pill {
  @include viewerPanel.viewer-pill;
}

.viewer-3d__panel {
  @include viewerPanel.viewer-toolbar-panel;
}

.viewer-3d__pill-button {
  &--percent {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--control-height-sm);
    min-width: var(--viewer-percent-min-width);
    padding: 0 var(--space-4);
    border: none;
    border-radius: var(--radius-card);
    background: transparent;
    font-family: var(--font-body);
    font-size: var(--text-mono);
    line-height: var(--leading-mono);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    transition: background-color var(--duration-base) var(--ease-out), color var(--duration-base) var(--ease-out);

    &:hover {
      background: var(--surface-hover);
    }
  }
}
</style>
