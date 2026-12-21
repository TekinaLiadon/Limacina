<script setup lang="ts">
import { computed, defineComponent, h, onBeforeUnmount, onMounted, ref, toRaw, type Ref, type VNode } from 'vue'
import { useViewerControls } from '@/03-widgets/tabs/settings/viewerControls'
import {
  useCpmViewer,
  useFiguraViewer,
  useSkinViewer,
  type ActiveCpmAnimation,
  type BannerCharacterSource,
  type FiguraViewerSource,
} from '@/04-features'
import type { CPMChild, CPMData } from '@/05-entities'
import { reportError } from '@/06-shared'

const props = defineProps<{
  source: BannerCharacterSource | null
  isLoading?: boolean
}>()

const controls = useViewerControls()

const skinUrl = computed((): string => (props.source?.kind === 'skin' ? props.source.url : ''))
const slim = computed((): boolean => (props.source?.kind === 'skin' ? props.source.slim : false))
const cpmData = computed((): CPMData | null =>
  props.source?.kind === 'cpm' ? toRaw(props.source.data) : null,
)
const figuraSource = computed((): FiguraViewerSource | null =>
  props.source?.kind === 'figura' ? toRaw(props.source.source) : null,
)

const collectLayerIds = (config: CPMData['config'] | null): number[] => {
  if (config === null) return []
  const ids = new Set<number>()
  const visitChild = (child: CPMChild): void => {
    if (typeof child.storeID === 'number') ids.add(child.storeID)
    child.children?.forEach(visitChild)
  }
  for (const element of config.elements) {
    element.children?.forEach(visitChild)
  }
  return [...ids]
}

const activeLayerIds = computed((): number[] => collectLayerIds(cpmData.value?.config ?? null))
const activeAnimations = computed((): ActiveCpmAnimation[] => [])
const isAnimationPlaying = ref<boolean>(false)
const animationSpeed = ref<number>(1)
const isAnimationLooped = ref<boolean>(false)

const handleTextureError = (url: string): void => {
  reportError('Не удалось загрузить текстуру персонажа', new Error(url))
}

const createStage = (name: string, setupViewer: (container: Ref<HTMLDivElement | null>) => void) =>
  defineComponent({
    name,
    setup(): () => VNode {
      const container = ref<HTMLDivElement | null>(null)
      setupViewer(container)
      onMounted(() => {
        controls.autoRotate.value = true
      })
      onBeforeUnmount(() => {
        controls.autoRotate.value = false
      })
      return (): VNode => h('div', { ref: container, class: 'banner-character__stage' })
    },
  })

const TRANSPARENT_BACKGROUND = 'transparent'

const SkinStage = createStage('BannerSkinStage', (container) => {
  useSkinViewer({
    container,
    skinUrl,
    controls,
    slim,
    options: {
      onTextureError: handleTextureError,
      background: TRANSPARENT_BACKGROUND,
    },
  })
})

const CpmStage = createStage('BannerCpmStage', (container) => {
  useCpmViewer({
    container,
    cpmData,
    activeLayerIds,
    controls,
    activeAnimations,
    isAnimationPlaying,
    animationSpeed,
    isAnimationLooped,
    options: { onTextureError: handleTextureError, background: TRANSPARENT_BACKGROUND },
  })
})

const FiguraStage = createStage('BannerFiguraStage', (container) => {
  useFiguraViewer(container, figuraSource, controls, {
    onTextureError: handleTextureError,
    background: TRANSPARENT_BACKGROUND,
  })
})
</script>

<template>
  <div class="banner-character" aria-hidden="true">
    <div class="banner-character__shadow" />
    <SkinStage v-if="source?.kind === 'skin'" />
    <CpmStage v-else-if="source?.kind === 'cpm'" />
    <FiguraStage v-else-if="source?.kind === 'figura'" />
    <div v-if="source === null" class="banner-character__placeholder" />
  </div>
</template>

<style lang="scss">
.banner-character {
  position: relative;
  width: 100%;
  height: 100%;
  pointer-events: none;

  &__stage {
    position: absolute;
    inset: 0;
  }

  &__shadow {
    position: absolute;
    top: calc(50% + var(--home-character-shadow-top));
    left: calc(50% - var(--space-4));
    width: var(--home-character-shadow-width);
    height: var(--home-character-shadow-height);
    border-radius: var(--radius-circle);
    background: var(--overlay);
    opacity: var(--home-character-shadow-opacity);
    filter: blur(var(--home-character-shadow-blur));
    transform: translate(-50%, -50%);
  }

  &__placeholder {
    position: absolute;
    inset: var(--space-8);
    border-radius: var(--radius-circle);
    background: var(--surface-subtle);
  }
}
</style>
