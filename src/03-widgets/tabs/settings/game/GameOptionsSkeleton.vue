<script setup lang="ts">
import { Skeleton } from '@/06-shared'

withDefaults(defineProps<{
  lines?: number
}>(), {
  lines: 6,
})
</script>

<template>
  <div class="game-options-skeleton">
    <Skeleton
      v-for="index in lines"
      :key="index"
      variant="line"
      height="var(--control-height)"
      aria-hidden="true"
    />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.game-options-skeleton {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-24);
  align-items: start;
  width: 100%;

  @include breakpoints.media-under-sm {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
