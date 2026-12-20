<script setup lang="ts">
const props = withDefaults(defineProps<{
  text?: string
  local?: boolean
}>(), {
  text: 'Получение данных',
  local: false,
})
</script>

<template>
  <div class="preloader" :class="{ 'preloader--local': props.local }" role="status" aria-live="polite">
    <span class="preloader__spinner" aria-hidden="true" />
    <div class="preloader__text">{{ props.text }}</div>
  </div>
</template>

<style lang="scss">
.preloader {
  position: fixed;
  inset: 0;
  width: 100%;
  height: 100%;
  z-index: var(--z-preloader);
  background: var(--app-bg);
  display: flex;
  flex-direction: column;
  justify-content: center;
  align-items: center;
  gap: var(--space-20);

  &--local {
    position: absolute;
    background: var(--login-bg-form);
  }

  &__spinner {
    width: var(--preloader-size);
    height: var(--preloader-size);
    border: var(--preloader-thickness) solid var(--border-strong);
    border-top-color: var(--login-accent);
    border-radius: var(--radius-circle);
    animation: preloader-spin var(--duration-spin) linear infinite;
  }

  &__text {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    font-weight: var(--weight-medium);
    color: var(--login-text-muted);
  }
}

:root[data-animations='off'] .preloader__spinner {
  animation: none;
}

@keyframes preloader-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
