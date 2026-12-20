<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(defineProps<{
  progress: number
  animated?: boolean
  ariaLabel?: string
  showLabel?: boolean
}>(), {
  animated: true,
  ariaLabel: 'Прогресс',
  showLabel: true,
})

const clampedProgress = computed((): number => Math.min(100, Math.max(0, props.progress)))
const roundedProgress = computed((): number => Math.round(clampedProgress.value))
const fillTransform = computed((): string => `scaleX(${clampedProgress.value / 100})`)
</script>

<template>
  <div
    class="progress-bar"
    role="progressbar"
    :aria-label="props.ariaLabel"
    :aria-valuenow="roundedProgress"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuetext="`${roundedProgress}%`"
  >
    <div class="progress-bar__track">
      <div
        class="progress-bar__fill"
        :class="{ 'progress-bar__fill--static': !props.animated }"
        :style="{ transform: fillTransform }"
      />
    </div>
    <span v-if="props.showLabel" class="progress-bar__label">{{ roundedProgress }}%</span>
  </div>
</template>

<style lang="scss">
.progress-bar {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  width: 100%;

  &__track {
    flex: 1;
    height: var(--progress-height);
    background: var(--surface-active);
    box-shadow: inset 0 0 0 1px var(--border-subtle);
    border-radius: var(--radius-pill);
    overflow: hidden;
  }

  &__fill {
    width: 100%;
    height: 100%;
    transform-origin: left;
    background: var(--login-accent);
    border-radius: var(--radius-pill);
    transition: transform var(--duration-base) var(--ease-out);

    &--static {
      transition: none;
    }
  }

  &__label {
    min-width: var(--space-40);
    text-align: right;
    font-family: var(--font-mono);
    font-size: var(--text-mono);
    color: var(--login-text-secondary);
    font-variant-numeric: tabular-nums;
  }
}
</style>
