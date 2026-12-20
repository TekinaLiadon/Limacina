<script setup lang="ts">
withDefaults(defineProps<{
  title?: string
  subtitle?: string
}>(), {
  title: '',
  subtitle: '',
})
</script>

<template>
  <header v-if="title !== ''" class="settings-page-header">
    <div class="settings-page-header__text">
      <h2 class="settings-page-header__title">{{ title }}</h2>
      <p v-if="subtitle !== ''" class="settings-page-header__subtitle">{{ subtitle }}</p>
    </div>
    <div v-if="$slots.actions" class="settings-page-header__actions">
      <slot name="actions" />
    </div>
  </header>
</template>

<style lang="scss">
.settings-page-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-16);
  margin-bottom: calc(var(--space-16) + var(--space-2));

  &__text {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  &__title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__subtitle {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-button);
    color: var(--login-text-muted);
  }

  &__actions {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    flex-shrink: 0;
  }
}
</style>
