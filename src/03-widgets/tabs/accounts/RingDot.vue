<script setup lang="ts">
const props = defineProps<{
  state: 'lit' | 'pending' | 'checking' | 'error'
}>()
</script>

<template>
  <span class="ring-dot" :class="`ring-dot--${props.state}`" aria-hidden="true" />
</template>

<style lang="scss">
.ring-dot {
  display: block;
  width: var(--ring-dot-size);
  height: var(--ring-dot-size);
  flex-shrink: 0;
  border-radius: var(--radius-circle);
  background: var(--surface-input);
  box-shadow: inset 0 0 0 var(--space-2) var(--border-strong);

  &--lit {
    background: var(--login-accent);
    box-shadow: 0 0 0 var(--space-2) var(--surface-card), var(--elevation-small);
  }

  &--error {
    background: var(--error);
    box-shadow: inset 0 0 0 var(--space-2) var(--error-border);
  }

  &--checking {
    border: var(--space-2) solid var(--login-accent);
    border-top-color: transparent;
    background: var(--surface-card);
    box-shadow: 0 0 0 var(--space-2) var(--surface-card), var(--elevation-small);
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
