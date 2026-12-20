<script setup lang="ts">
import { computed } from 'vue'
import { Button, type StepProgressItem } from '@/06-shared'
import { buildLaunchDial, type LaunchDialState } from '@/04-features'

import LaunchDial from './LaunchDial.vue'

const props = withDefaults(defineProps<{
  progress: number
  steps: StepProgressItem[]
  isCancelPending: boolean
  isInterrupted: boolean
  isGameStarted?: boolean
}>(), {
  isGameStarted: false,
})

const emit = defineEmits<{
  cancel: []
}>()

const state = computed((): LaunchDialState => buildLaunchDial(props.steps, props.progress))

const isCurrentStep = (key: string): boolean => key === state.value.currentId

const handleCancel = (): void => {
  if (props.isCancelPending) return
  emit('cancel')
}
</script>

<template>
  <div class="launch-progress-scene">
    <LaunchDial class="launch-progress-scene__dial" :state="state" />

    <div class="launch-progress-scene__info">
      <h2 class="launch-progress-scene__title">{{ state.title }}</h2>
      <p class="launch-progress-scene__step" aria-live="polite">{{ state.currentLabel }}</p>
      <p v-if="state.currentProgress" class="launch-progress-scene__progress">{{ state.currentProgress }}</p>
      <p v-if="state.logLine" class="launch-progress-scene__log">{{ state.logLine }}</p>
      <p v-if="props.isInterrupted" class="launch-progress-scene__hint">
        Запуск был прерван перезагрузкой окна, отмените и запустите заново
      </p>
      <p v-if="state.isLaunchingGame" class="launch-progress-scene__hint">
        Игра запускается, окно откроется автоматически
      </p>
    </div>

    <div class="launch-progress-scene__steps">
      <span class="launch-progress-scene__steps-title">Шаги запуска</span>
      <ul class="launch-progress-scene__steps-list">
        <li
          v-for="step in state.steps"
          :key="step.key"
          class="launch-progress-scene__step-row"
          :class="{ 'launch-progress-scene__step-row--current': isCurrentStep(step.key) }"
        >
          <span
            class="launch-progress-scene__step-node"
            :class="isCurrentStep(step.key)
              ? 'launch-progress-scene__step-node--current'
              : 'launch-progress-scene__step-node--pending'"
          >
            <span
              v-if="isCurrentStep(step.key)"
              class="launch-progress-scene__step-dot"
            />
          </span>
          <span class="launch-progress-scene__step-label">{{ step.label }}</span>
          <span v-if="step.total > 0" class="launch-progress-scene__step-progress">
            {{ step.current }} из {{ step.total }}
          </span>
        </li>
      </ul>
    </div>

    <Button
      v-if="!props.isGameStarted"
      class="launch-progress-scene__cancel btn-secondary"
      :aria-busy="props.isCancelPending ? 'true' : undefined"
      :aria-disabled="props.isCancelPending ? 'true' : undefined"
      @click="handleCancel"
    >
      {{ props.isCancelPending ? 'Завершаем текущий шаг' : 'Отменить' }}
    </Button>
  </div>
</template>

<style lang="scss">
$launch-steps-min-width: 800px;

.launch-progress-scene {
  position: absolute;
  inset: 0;
  container-type: inline-size;
  text-align: left;

  &__dial {
    position: absolute;
    top: calc(var(--space-32) + var(--space-4));
    left: calc(var(--space-32) + var(--space-4));
  }

  &__info {
    position: absolute;
    top: calc(var(--space-32) + var(--space-8));
    left: calc(var(--space-32) + var(--space-4) + var(--launch-dial-size) + var(--space-20));
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-8);
    max-width: calc(var(--launch-step-text-max-width) + var(--space-20));
  }

  &__title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    color: var(--login-text-primary);
  }

  &__step {
    max-width: var(--launch-step-text-max-width);
    margin: 0;
    overflow-wrap: anywhere;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-primary);
  }

  &__progress {
    margin: 0;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-secondary);
    font-variant-numeric: tabular-nums;
  }

  &__log {
    margin: calc(var(--space-16) + var(--space-4)) 0 0;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: var(--text-mono);
    line-height: var(--leading-mono);
    color: var(--login-text-muted);
  }

  &__hint {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
  }

  &__cancel {
    position: absolute;
    top: var(--home-banner-play-top);
    left: calc(var(--space-32) + var(--space-4));

    &[aria-busy='true'] {
      opacity: 0.5;
      cursor: progress;
    }
  }

  &__steps {
    position: absolute;
    inset:
      calc(var(--space-32) + var(--space-4))
      calc(var(--space-32) + var(--space-4))
      calc(var(--space-32) + var(--space-4))
      calc(var(--space-32) + var(--space-4) + var(--launch-dial-size) + var(--space-20) + var(--launch-step-text-max-width) + var(--space-20));
    display: none;
    flex-direction: column;
    padding-left: var(--space-32);
    border-left: 1px solid var(--border-subtle);
  }

  &__steps-title {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
  }

  &__steps-list {
    display: flex;
    flex-direction: column;
    margin: var(--space-12) 0 0;
    padding: 0;
    list-style: none;
  }

  &__step-row {
    display: flex;
    align-items: flex-start;
    gap: var(--space-12);
    min-height: var(--launch-step-row-gap);
    padding-top: var(--space-4);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    letter-spacing: var(--tracking-body);
    color: var(--login-text-muted);

    &--current {
      font-weight: var(--weight-semibold);
      color: var(--login-text-primary);
    }
  }

  &__step-node {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    border-radius: var(--radius-circle);

    &--current {
      width: var(--launch-step-node-size);
      height: var(--launch-step-node-size);
      margin-top: calc((var(--space-20) - var(--launch-step-node-size)) / 2);
      box-shadow: inset 0 0 0 var(--space-2) var(--login-accent);
    }

    &--pending {
      width: var(--launch-step-node-size-pending);
      height: var(--launch-step-node-size-pending);
      margin-top: calc((var(--space-20) - var(--launch-step-node-size-pending)) / 2);
      margin-inline: calc((var(--launch-step-node-size) - var(--launch-step-node-size-pending)) / 2);
      box-shadow: inset 0 0 0 1px var(--border-strong);
    }
  }

  &__step-dot {
    width: var(--launch-step-dot-size);
    height: var(--launch-step-dot-size);
    border-radius: var(--radius-circle);
    background: var(--login-accent);
  }

  &__step-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  &__step-progress {
    flex-shrink: 0;
    margin-left: auto;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    font-weight: var(--weight-regular);
    color: var(--login-text-secondary);
    font-variant-numeric: tabular-nums;
  }

  @container (min-width: #{$launch-steps-min-width}) {
    .launch-progress-scene__steps {
      display: flex;
    }
  }
}
</style>
