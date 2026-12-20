<script setup lang="ts">
import { computed } from 'vue'
import { Checkbox } from '@/06-shared'
import { useCpmAnimations } from '@/04-features'
import CpmAnimationPanel from '../CpmAnimationPanel.vue'
import CpmTabbedPanel from '../CpmTabbedPanel.vue'
import SettingsSection from '../SettingsSection.vue'
import type { CpmTabbedPanelData } from '../cpmTabbedPanel'
import CpmViewer from '../CpmViewer.vue'
import ModelTabContentViewer from './ModelTabContentViewer.vue'
import ModelTabViewer from './ModelTabViewer.vue'
import { useModelTabContent } from './useModelTabContent'
import { EMPTY_STATES, FORMAT_HINTS, LIST_TITLES, MODEL_MAX_BYTES } from './copy'

const props = withDefaults(defineProps<{
  active?: boolean
}>(), { active: true })

const model = useModelTabContent({
  format: 'cpm',
  active: (): boolean => props.active,
})

const {
  cpmData,
  activeLayerIds,
  showEmptyLayers,
  layerPanelData,
  visibleLayerKeys,
  setVisibleLayerKeys,
  setTextureError,
  hasModel,
} = model

const {
  animationGroups,
  selectedAnimationIds,
  activeAnimations,
  isAnimationPlaying,
  isAnimationLooped,
  animationSpeed,
  canSpeedDown,
  canSpeedUp,
  toggleAnimationPlayback,
  toggleAnimationLoop,
  speedDown,
  speedUp,
} = useCpmAnimations(cpmData)

const hasAnimations = computed((): boolean => animationGroups.value.length > 0)

const animationTabs = computed((): CpmTabbedPanelData => {
  const data: CpmTabbedPanelData = { tabs: [] }
  for (const group of animationGroups.value) {
    const tab = group.group ?? 'Без группы'
    data.tabs.push(tab)
    data[tab] = group.animations.map((animation) => ({
      id: animation.id,
      label: animation.name,
    }))
  }
  return data
})

const setPlaying = (playing: boolean): void => {
  isAnimationPlaying.value = playing
}
</script>

<template>
  <div class="model-tab__panel">
    <ModelTabContentViewer
      :model="model"
      drop-hint="Перетащите файл модели в просмотр или загрузите кнопкой"
      show-model-name
      :format-hint="FORMAT_HINTS.cpm(MODEL_MAX_BYTES)"
      :list-title="LIST_TITLES.cpm"
    >
      <template #viewer>
        <ModelTabViewer :active="props.active" :has-model="hasModel" :empty-text="EMPTY_STATES.cpm">
          <CpmViewer
            v-if="cpmData !== null"
            :cpm-data="cpmData"
            :active-layers="activeLayerIds"
            :active-animations="activeAnimations"
            :is-animation-playing="isAnimationPlaying"
            :animation-speed="animationSpeed"
            :is-animation-looped="isAnimationLooped"
            @playing-changed="setPlaying"
            @animation-finished="setPlaying(false)"
            @load-error="setTextureError"
          />
        </ModelTabViewer>
      </template>
    </ModelTabContentViewer>

    <SettingsSection v-if="hasModel" title="Анимации и слои">
      <div class="model-tab__animation-card">
        <CpmAnimationPanel
          v-if="hasAnimations"
          v-model="selectedAnimationIds"
          :data="animationTabs"
          :has-animation="activeAnimations.length > 0"
          :is-playing="isAnimationPlaying"
          :is-looped="isAnimationLooped"
          :speed="animationSpeed"
          :can-speed-down="canSpeedDown"
          :can-speed-up="canSpeedUp"
          @toggle-play="toggleAnimationPlayback"
          @toggle-loop="toggleAnimationLoop"
          @speed-down="speedDown"
          @speed-up="speedUp"
        />
        <CpmTabbedPanel
          class="model-tab__layer-panel"
          :data="layerPanelData"
          :model-value="visibleLayerKeys"
          title="Слои"
          count-prefix="Показано"
          :show-selection="false"
          empty-data-label="В модели нет слоёв"
          @update:model-value="setVisibleLayerKeys"
        >
          <template #actions>
            <Checkbox
              v-model="showEmptyLayers"
              label="Показать пустые слои"
            />
          </template>
        </CpmTabbedPanel>
      </div>
    </SettingsSection>
  </div>
</template>
