<script setup lang="ts">
import type { StepProgressItem } from '@/06-shared'

defineProps<{
  steps: StepProgressItem[]
}>()

const onBeforeLeave = (el: Element): void => {
  const item = el as HTMLElement
  item.style.left = `${item.offsetLeft}px`
  item.style.top = `${item.offsetTop}px`
  item.style.width = `${item.offsetWidth}px`
}

const STATUS_META: Record<StepProgressItem['status'], { modifier: string; icon: string }> = {
  pending: { modifier: 'step-progress__indicator--pending', icon: '○' },
  active: { modifier: 'step-progress__indicator--active', icon: '●' },
  done: { modifier: 'step-progress__indicator--done', icon: '✓' },
  error: { modifier: 'step-progress__indicator--error', icon: '✕' },
}

const subLabel = (step: StepProgressItem): string => {
  if (step.status === 'error' && step.error) return step.error
  if (step.status === 'done' && step.skipped) return 'Уже установлено'
  if (step.status === 'active' && step.detail) return step.detail
  return ''
}
</script>

<template>
  <div class="step-progress">
    <TransitionGroup name="step-progress-fade" @before-leave="onBeforeLeave">
      <div
        v-for="step in steps"
        :key="step.key"
        class="step-progress__item"
        :class="`step-progress__item--${step.status}`"
      >
        <div class="step-progress__indicator" :class="STATUS_META[step.status].modifier">
          {{ STATUS_META[step.status].icon }}
        </div>
        <div class="step-progress__content">
          <span class="step-progress__label">
            {{ step.label }}
            <span v-if="step.status === 'active' && step.total > 0" class="step-progress__counter">
              {{ step.current }}/{{ step.total }}
            </span>
          </span>
          <span v-if="subLabel(step)" class="step-progress__sublabel">{{ subLabel(step) }}</span>
        </div>
      </div>
    </TransitionGroup>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.step-progress {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);
  position: relative;

  &__item {
    display: flex;
    align-items: flex-start;
    gap: var(--space-12);
    opacity: 0.5;
    transition: opacity var(--duration-base) var(--ease-out);

    &--active,
    &--done,
    &--error {
      opacity: 1;
    }
  }

  &__indicator {
    @include mixins.box(var(--step-indicator-size));

    font-size: var(--text-caption);
    font-weight: var(--weight-medium);
    transition: background-color var(--duration-base) var(--ease-out), box-shadow var(--duration-base) var(--ease-out);

    &--active {
      background: var(--login-accent);
      color: var(--text-on-accent);
      box-shadow: 0 0 0 var(--space-4) var(--accent-active-bg);
      animation: step-progress-pop var(--duration-slow) var(--ease-out);
    }

    &--pending {
      box-shadow: var(--elevation-inset);
      color: var(--login-text-muted);
    }

    &--done {
      background: var(--accent-active-bg);
      box-shadow: var(--elevation-inset);
      color: var(--accent-text);
      animation: step-progress-pop var(--duration-slow) var(--ease-out);
    }

    &--error {
      background: var(--error-bg);
      box-shadow: inset 0 0 0 1px var(--error-border);
      color: var(--error);
    }
  }

  &__content {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    text-align: left;
    min-width: 0;
  }

  &__label {
    @include mixins.text(body-sm, secondary);
  }

  &__counter {
    font-variant-numeric: tabular-nums;
    color: var(--login-text-primary);
    margin-left: var(--space-8);
  }

  &__sublabel {
    @include mixins.text(caption, muted);

    overflow-wrap: anywhere;
  }

  &__item--active &__label,
  &__item--done &__label {
    color: var(--login-text-primary);
  }

  &__item--error &__sublabel {
    color: var(--error);
  }
}

.step-progress-fade-move,
.step-progress-fade-enter-active,
.step-progress-fade-leave-active {
  transition: opacity var(--duration-base) var(--ease-out), transform var(--duration-slow) var(--ease-in-out);
}

.step-progress-fade-enter-from {
  opacity: 0;
  transform: translateX(var(--space-24));
}

.step-progress-fade-leave-to {
  opacity: 0;
  transform: translateX(calc(-1 * var(--space-48)));
}

.step-progress-fade-leave-active {
  position: absolute;
}

@keyframes step-progress-pop {
  0% {
    transform: scale(0.6);
  }

  60% {
    transform: scale(1.15);
  }

  100% {
    transform: scale(1);
  }
}
</style>
