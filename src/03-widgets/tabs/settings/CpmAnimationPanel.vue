<script setup lang="ts">
import { computed } from 'vue'
import { Icon, IconButton } from '@/06-shared'
import CpmTabbedPanel from './CpmTabbedPanel.vue'
import type { CpmTabbedPanelData } from './cpmTabbedPanel'

const props = defineProps<{
  data: CpmTabbedPanelData
  modelValue: string[]
  hasAnimation: boolean
  isPlaying: boolean
  isLooped: boolean
  speed: number
  canSpeedDown: boolean
  canSpeedUp: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string[]]
  'toggle-play': []
  'toggle-loop': []
  'speed-down': []
  'speed-up': []
}>()

const speedLabel = computed((): string =>
  `${props.speed.toFixed(2).replace(/\.?0+$/, '')}×`,
)

const clearSelection = (): void => {
  emit('update:modelValue', [])
}
</script>

<template>
  <CpmTabbedPanel
    class="cpm-animation-panel"
    :data="data"
    :model-value="modelValue"
    title="Анимации"
    count-prefix="Выбрано"
    empty-data-label="В модели пока нет анимаций"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <template #actions>
      <div class="cpm-animation-panel__transport">
        <IconButton
          :label="isPlaying ? 'Пауза' : 'Воспроизвести'"
          :disabled="!hasAnimation"
          @click="emit('toggle-play')"
        >
          <Icon :type="isPlaying ? 'pause' : 'play'" />
        </IconButton>
        <IconButton
          label="Повторять анимацию"
          :disabled="!hasAnimation"
          :aria-pressed="isLooped"
          @click="emit('toggle-loop')"
        >
          <Icon type="repeat" />
        </IconButton>
        <span class="cpm-animation-panel__divider" aria-hidden="true" />
        <div class="cpm-animation-panel__speed">
          <IconButton label="Замедлить анимацию" icon="minus" :disabled="!canSpeedDown" @click="emit('speed-down')" />
          <span class="cpm-animation-panel__speed-value">{{ speedLabel }}</span>
          <IconButton label="Ускорить анимацию" icon="plus" :disabled="!canSpeedUp" @click="emit('speed-up')" />
        </div>
        <button
          class="cpm-animation-panel__clear"
          type="button"
          :disabled="modelValue.length === 0"
          @click="clearSelection"
        >
          Сбросить
        </button>
        <slot name="actions" />
      </div>
    </template>
  </CpmTabbedPanel>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.cpm-animation-panel {
  @include mixins.slider-header('speed-value', $header: false);

  &__transport {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  &__divider {
    @include mixins.tool-divider;
  }

  &__speed {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    flex-shrink: 0;
  }

  &__speed-value {
    min-width: var(--cpm-speed-value-min-width);
    text-align: center;
  }

  &__clear {
    @include mixins.ghost-button(var(--radius-badge));
    @include mixins.text(caption, muted);
    @include mixins.interactive($hover: false);

    flex-shrink: 0;
    padding: var(--pad-item);
  }
}
</style>
