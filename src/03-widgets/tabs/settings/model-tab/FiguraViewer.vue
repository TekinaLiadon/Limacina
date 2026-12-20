<script setup lang="ts">
import { defineComponent, h, ref, toRef, type PropType, type VNode } from 'vue'
import { useFiguraViewer, type FiguraViewerSource } from '@/04-features'
import { useViewerControls } from '../viewerControls'
import Viewer3D from '../Viewer3D.vue'

const props = withDefaults(defineProps<{
  source: FiguraViewerSource | null
  ariaLabel?: string
}>(), {
  ariaLabel: 'Просмотр аватара Figura',
})

const emit = defineEmits<{
  'texture-error': []
}>()

const FiguraCanvas = defineComponent({
  name: 'FiguraCanvas',
  props: {
    source: {
      type: Object as PropType<FiguraViewerSource | null>,
      default: null,
    },
    label: {
      type: String,
      required: true,
    },
  },
  emits: ['texture-error'],
  setup(canvasProps, { emit: canvasEmit }): () => VNode {
    const container = ref<HTMLDivElement | null>(null)

    useFiguraViewer(container, toRef(canvasProps, 'source'), useViewerControls(), {
      enableZoom: true,
      onTextureError: (): void => {
        canvasEmit('texture-error')
      },
    })

    return (): VNode =>
      h('div', {
        ref: container,
        class: 'figura-viewer__canvas',
        role: 'img',
        'aria-label': canvasProps.label,
      })
  },
})
</script>

<template>
  <Viewer3D :fullscreen-label="props.ariaLabel" :empty="source === null">
    <div class="figura-viewer">
      <div class="figura-viewer__stage">
        <FiguraCanvas :source="source" :label="props.ariaLabel" @texture-error="emit('texture-error')" />
        <p v-if="$slots.empty" class="figura-viewer__empty">
          <slot name="empty" />
        </p>
      </div>
    </div>
  </Viewer3D>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.figura-viewer {
  &__stage {
    position: relative;
    width: 100%;
  }

  &__empty {
    @include mixins.caption-hint;

    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-16);
    pointer-events: none;
  }

  &__canvas {
    @include mixins.viewer-canvas;
  }
}
</style>
