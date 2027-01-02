<script setup lang="ts">
const props = defineProps<{
  state: 'lit' | 'pending' | 'checking' | 'error'
}>()
</script>

<template>
  <span class="ring-dot" :class="`ring-dot--${props.state}`" aria-hidden="true" />
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.ring-dot {
  @include mixins.box(var(--ring-dot-size));

  background: var(--surface-input);
  box-shadow: inset 0 0 0 var(--space-2) var(--border-strong);

  &--lit {
    background: var(--login-accent);
    box-shadow: var(--ring-surface), var(--elevation-small);
  }

  &--error {
    background: var(--error);
    box-shadow: var(--ring-error);
  }

  &--checking {
    border: var(--space-2) solid var(--login-accent);
    border-top-color: transparent;
    background: var(--surface-card);
    box-shadow: var(--ring-surface), var(--elevation-small);
    animation: ring-dot-spin var(--duration-spin) var(--ease-in-out) infinite;
  }
}

:root[data-animations='off'] .ring-dot--checking {
  animation: none;
}

@keyframes ring-dot-spin {
  from {
    transform: rotate(0deg);
  }

  to {
    transform: rotate(360deg);
  }
}
</style>
