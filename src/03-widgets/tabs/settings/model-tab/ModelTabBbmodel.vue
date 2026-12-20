<script setup lang="ts">
import { computed } from 'vue'
import CpmViewer from '../CpmViewer.vue'
import ModelTabContentViewer from './ModelTabContentViewer.vue'
import ModelTabViewer from './ModelTabViewer.vue'
import { useModelTabContent } from './useModelTabContent'
import {
  BLOCKBENCH_CARD_HINT,
  BLOCKBENCH_CARD_TITLE,
  EMPTY_STATES,
  FORMAT_HINTS,
  LIST_TITLES,
  MODEL_MAX_BYTES,
} from './copy'

const BBMODEL_ACCEPT = '.bbmodel'
const BBMODEL_EXTENSIONS = ['bbmodel']

const props = withDefaults(defineProps<{
  active?: boolean
}>(), { active: true })

const model = useModelTabContent({
  format: 'bbmodel',
  accept: BBMODEL_ACCEPT,
  extensions: BBMODEL_EXTENSIONS,
  active: (): boolean => props.active,
})

const { cpmData, activeLayerIds, setTextureError, modelName, hasModel } = model

const elementCount = computed((): number => cpmData.value?.config.elements.length ?? 0)
const animationCount = computed((): number => cpmData.value?.animations?.length ?? 0)
const displayName = computed((): string => `${modelName.value}.bbmodel`)
</script>

<template>
  <div class="model-tab__panel">
    <ModelTabContentViewer
      :model="model"
      :format-hint="FORMAT_HINTS.blockbench(MODEL_MAX_BYTES)"
      :list-title="LIST_TITLES.blockbench"
    >
      <template #viewer>
        <ModelTabViewer :active="props.active" :has-model="hasModel" :empty-text="EMPTY_STATES.blockbench">
          <CpmViewer
            v-if="cpmData !== null"
            :cpm-data="cpmData"
            :active-layers="activeLayerIds"
            @load-error="setTextureError"
          />
        </ModelTabViewer>
      </template>
      <template #details>
        <div v-if="hasModel" class="model-tab__bbmodel-card">
          <p class="model-tab__bbmodel-title">{{ BLOCKBENCH_CARD_TITLE }}</p>
          <p class="model-tab__bbmodel-name">{{ displayName }}</p>
          <div class="model-tab__bbmodel-stats">
            <div class="model-tab__bbmodel-stat">
              <span class="model-tab__bbmodel-label">Элементы</span>
              <span class="model-tab__bbmodel-value">{{ elementCount }}</span>
            </div>
            <div class="model-tab__bbmodel-stat">
              <span class="model-tab__bbmodel-label">Анимации</span>
              <span class="model-tab__bbmodel-value">{{ animationCount }}</span>
            </div>
          </div>
          <p class="model-tab__bbmodel-hint">{{ BLOCKBENCH_CARD_HINT }}</p>
        </div>
      </template>
    </ModelTabContentViewer>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.model-tab {
  &__bbmodel-card {
    @include mixins.subtle-card;

    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    text-align: left;
  }

  &__bbmodel-title {
    margin: 0;
    font-size: var(--text-subheading);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
  }

  &__bbmodel-name {
    margin: 0;
    font-size: var(--text-body-sm);
    color: var(--login-text-secondary);
  }

  &__bbmodel-stats {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-24);
  }

  &__bbmodel-stat {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  &__bbmodel-label {
    @include mixins.eyebrow;
  }

  &__bbmodel-value {
    font-size: var(--text-heading-sm);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
    font-variant-numeric: tabular-nums;
  }

  &__bbmodel-hint {
    @include mixins.caption-hint(left);
  }
}
</style>
