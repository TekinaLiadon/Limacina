<script setup lang="ts">
import { useId } from 'vue'

withDefaults(defineProps<{
  label: string
  hint?: string
  value?: string
  kind?: 'line' | 'slider' | 'info'
  wide?: boolean
}>(), {
  hint: '',
  value: '',
  kind: 'line',
  wide: false,
})

const labelId = useId()
</script>

<template>
  <div
    class="settings-row"
    :class="[`settings-row--${kind}`, { 'settings-row--wide': wide }]"
    :role="kind === 'info' ? 'group' : undefined"
    :aria-labelledby="kind === 'info' ? labelId : undefined"
  >
    <div class="settings-row__text">
      <span :id="labelId" class="settings-row__label">{{ label }}</span>
      <span v-if="hint" class="settings-row__hint">{{ hint }}</span>
    </div>
    <span v-if="kind === 'info'" class="settings-row__value">{{ value }}</span>
    <div v-else class="settings-row__control">
      <div v-if="$slots.default" class="settings-row__field">
        <slot :label-id="labelId" />
      </div>
      <div v-if="$slots.copy" class="settings-row__copy">
        <slot name="copy" />
      </div>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.settings-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(var(--settings-control-width), auto);
  gap: var(--space-12);
  align-items: center;
  width: 100%;
  min-height: var(--settings-row-height);

  &__text {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  &__label {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-primary);
    overflow-wrap: anywhere;
  }

  &__hint {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
    overflow-wrap: anywhere;
  }

  &__control {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-8);
    min-width: 0;
  }

  &__field {
    display: flex;
    flex: 1 1 auto;
    align-items: center;
    gap: var(--space-8);
    min-width: 0;

    > :first-child {
      flex: 1 1 auto;
      min-width: 0;
    }
  }

  &__copy {
    display: flex;
    flex-shrink: 0;
    align-items: center;
  }

  &__value {
    justify-self: end;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-secondary);
    text-align: right;
    overflow-wrap: anywhere;
  }

  &--slider {
    grid-template-columns: minmax(0, auto) minmax(var(--settings-control-width), 1fr);
    min-height: var(--settings-row-height-slider);
  }

  &--wide {
    grid-template-columns: minmax(0, 1fr) minmax(var(--settings-control-width), var(--settings-control-width-wide));
  }

  &--info {
    min-height: var(--settings-row-height-info);

    .settings-row__label {
      color: var(--login-text-secondary);
    }
  }

  @include breakpoints.media-under-sm {
    grid-template-columns: minmax(0, 1fr);
    min-height: 0;
    padding: var(--space-12) 0;

    &__control {
      justify-content: flex-start;
    }

    &__field {
      width: 100%;
    }
  }
}
</style>
