<script setup lang="ts">
import { ref } from 'vue'
import { SegmentedControl } from '@/06-shared'
import SettingsRow from './SettingsRow.vue'
import SettingsSection from './SettingsSection.vue'
import { SUBTABS_ARIA_LABEL } from './model-tab/copy'
import { MODEL_SUB_TABS, type ModelSubTab } from './model-tab/subTabs'
import ModelTabCpm from './model-tab/ModelTabCpm.vue'
import ModelTabBbmodel from './model-tab/ModelTabBbmodel.vue'
import ModelTabFigura from './model-tab/ModelTabFigura.vue'

const props = withDefaults(defineProps<{
  active?: boolean
}>(), { active: true })

const activeSubTab = ref<ModelSubTab>('cpm')
</script>

<template>
  <SettingsSection title="Модель">
    <div class="model-tab">
      <SettingsRow :label="SUBTABS_ARIA_LABEL">
        <template #default="{ labelId }">
          <div class="model-tab__format-control">
            <SegmentedControl
              class="model-tab__formats"
              :aria-labelledby="labelId"
              :options="MODEL_SUB_TABS"
              :model-value="activeSubTab"
              @update:model-value="activeSubTab = $event"
            />
          </div>
        </template>
      </SettingsRow>

      <div class="model-tab__panels">
        <ModelTabCpm v-show="activeSubTab === 'cpm'" :active="props.active && activeSubTab === 'cpm'" />
        <ModelTabBbmodel v-show="activeSubTab === 'bbmodel'" :active="props.active && activeSubTab === 'bbmodel'" />
        <ModelTabFigura v-show="activeSubTab === 'figura'" :active="props.active && activeSubTab === 'figura'" />
      </div>
    </div>
  </SettingsSection>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';
@use '@/01-app/assets/breakpoints';

.model-tab {
  display: flex;
  flex-direction: column;
  gap: var(--element-gap);

  &__format-control {
    display: flex;
    justify-content: flex-end;
    width: 100%;
  }

  &__panels {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__panel {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__viewer {
    position: relative;
    width: calc(var(--space-48) * 5);

    .viewer-3d {
      height: calc(var(--space-48) * 5 + var(--space-20));
    }

    .figura-viewer,
    .figura-viewer__stage {
      height: 100%;
    }

    .cpm-viewer__canvas,
    .figura-viewer__canvas {
      height: 100%;
    }
  }

  &__viewer-empty {
    @include mixins.caption-hint;
  }

  &__animation-card {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__layer-panel {
    width: 100%;
  }

  @include breakpoints.media-under-sm {
    &__format-control {
      justify-content: flex-start;
    }
  }
}
</style>
