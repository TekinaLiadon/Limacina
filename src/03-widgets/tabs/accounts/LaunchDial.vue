<script setup lang="ts">
import type { LaunchDialState } from '@/04-features'
import RingDot from './RingDot.vue'

type DotState = 'lit' | 'pending' | 'checking'

const props = defineProps<{
  state: LaunchDialState
}>()

const nodeClass = (index: number): string => {
  if (index <= props.state.done) return 'launch-dial__node--done'
  if (index === props.state.done + 1 && props.state.currentId !== '') return 'launch-dial__node--current'
  return 'launch-dial__node--pending'
}

const dotState = (index: number): DotState => {
  if (index <= props.state.done) return 'lit'
  if (index === props.state.done + 1 && props.state.currentId !== '') return 'checking'
  return 'pending'
}
</script>

<template>
  <div
    class="launch-dial"
    role="progressbar"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="props.state.percent"
    :aria-label="`Прогресс запуска ${props.state.percent}%, ${props.state.countLabel}`"
  >
    <svg class="launch-dial__arc" aria-hidden="true">
      <circle class="launch-dial__track" />
      <circle
        class="launch-dial__fill"
        :style="{
          '--launch-dial-fraction': props.state.fraction,
          strokeDasharray: `${props.state.fraction * 100} 100`,
        }"
        pathLength="100"
      />
    </svg>
    <span
      v-for="index in props.state.total"
      :key="index"
      class="launch-dial__node"
      :class="nodeClass(index)"
      :style="{ '--node-index': index - 1, '--node-total': props.state.total }"
      aria-hidden="true"
    >
      <RingDot :state="dotState(index)" />
    </span>
    <span class="launch-dial__center">
      <span class="launch-dial__percent">{{ props.state.percent }}%</span>
      <span class="launch-dial__count">{{ props.state.countLabel }}</span>
    </span>
  </div>
</template>

<style lang="scss">
.launch-dial {
  position: relative;
  flex-shrink: 0;
  width: var(--launch-dial-size);
  height: var(--launch-dial-size);

  &__arc {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    transform: rotate(-90deg);
  }

  &__track,
  &__fill {
    cx: calc(var(--launch-dial-size) / 2);
    cy: calc(var(--launch-dial-size) / 2);
    r: calc((var(--launch-dial-size) - var(--launch-dial-thickness)) / 2);
    fill: none;
    stroke-width: var(--launch-dial-thickness);
  }

  &__track {
    stroke: var(--surface-input);
  }

  &__fill {
    stroke: var(--login-accent);
  }

  &__node {
    --ring-dot-size: var(--launch-dial-node-size);

    position: absolute;
    top: 50%;
    left: 50%;
    width: var(--launch-dial-node-size);
    height: var(--launch-dial-node-size);
    margin: calc(var(--launch-dial-node-size) / -2);
    transform:
      rotate(calc(360deg / var(--node-total) * var(--node-index)))
      translateY(calc((var(--launch-dial-thickness) - var(--launch-dial-size)) / 2));
  }

  &__center {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
  }

  &__percent {
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    color: var(--login-text-primary);
  }

  &__count {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
  }
}
</style>
