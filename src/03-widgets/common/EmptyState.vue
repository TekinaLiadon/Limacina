<script setup lang="ts">
withDefaults(defineProps<{
  title: string
  text?: string
}>(), {
  text: '',
})
</script>

<template>
  <div class="empty-state">
    <span v-if="$slots.icon" class="empty-state__icon" aria-hidden="true">
      <slot name="icon" />
    </span>
    <h3 class="empty-state__title">{{ title }}</h3>
    <p v-if="text !== ''" class="empty-state__text">{{ text }}</p>
    <div v-if="$slots.default" class="empty-state__action">
      <slot />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.empty-state {
  @include mixins.empty-state;

  &__icon {
    @include mixins.empty-state-icon;
  }

  &__title {
    @include mixins.title-typography;
  }

  &__text {
    @include mixins.empty-state-text;

    max-width: var(--settings-row-width);
    margin: 0;
  }

  &__action {
    margin-top: var(--space-12);
  }
}
</style>
