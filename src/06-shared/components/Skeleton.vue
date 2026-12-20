<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(defineProps<{
  variant?: 'line' | 'list-item' | 'card'
  lines?: number
  iconShape?: 'circle' | 'square'
  width?: string
  height?: string
  flat?: boolean
  size?: 'sm' | 'md' | 'lg'
}>(), {
  variant: 'line',
  lines: 2,
  iconShape: 'circle',
  width: '',
  height: '',
  flat: false,
  size: 'md',
})

const lineIndexes = computed((): number[] =>
  Array.from({ length: Math.max(1, props.lines) }, (_, index) => index + 1),
)

const rootClass = computed((): string[] => {
  const classes = [`skeleton--${props.variant}`]
  if (props.flat) classes.push('skeleton--flat')
  if (props.size !== 'md') classes.push(`skeleton--${props.size}`)
  return classes
})

const rootStyle = computed((): Record<string, string | undefined> => ({
  width: props.width || undefined,
  height: props.variant === 'list-item' ? undefined : props.height || undefined,
}))
</script>

<template>
  <span
    class="skeleton"
    :class="rootClass"
    :style="rootStyle"
    aria-hidden="true"
  >
    <template v-if="props.variant === 'list-item'">
      <span
        class="skeleton__icon"
        :class="`skeleton__icon--${props.iconShape}`"
      />
      <span class="skeleton__body">
        <span
          v-for="index in lineIndexes"
          :key="index"
          class="skeleton__line"
          :class="{ 'skeleton__line--short': index === lineIndexes.length }"
        />
      </span>
    </template>
    <span v-else class="skeleton__line" />
  </span>
</template>

<style lang="scss">
.skeleton {
  display: block;
  position: relative;
  overflow: hidden;
  border-radius: var(--radius-badge);
  background: var(--surface-subtle);
  box-shadow: inset 0 0 0 1px var(--border-subtle);
  opacity: 0.6;

  &::after {
    content: '';
    position: absolute;
    inset: 0;
    transform: translate(-100%, -100%);
    background: linear-gradient(135deg, transparent 25%, var(--surface-hover) 50%, transparent 75%);
    animation: skeleton-shimmer var(--duration-shimmer) ease infinite;
  }

  &__icon {
    flex-shrink: 0;
    width: var(--space-40);
    height: var(--space-40);
    background: var(--surface-light);

    &--circle {
      border-radius: var(--radius-circle);
    }

    &--square {
      border-radius: var(--radius-card);
    }
  }

  &__body {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-8);
    flex: 1;
    min-width: 0;
  }

  &__line {
    display: block;
    height: calc(var(--text-body-sm) * var(--leading-body-sm));
    width: 100%;
    border-radius: var(--radius-badge);
    background: var(--surface-subtle);
    box-shadow: inset 0 0 0 1px var(--border-subtle);

    &--short {
      width: 60%;
    }
  }

  &--line {
    height: calc(var(--text-body-sm) * var(--leading-body-sm));
  }

  &--card {
    height: var(--skeleton-card-height);
  }

  &--flat {
    background: transparent;
    box-shadow: none;
  }

  &--list-item {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    padding: var(--space-8) var(--space-12);
    border-radius: var(--radius-card);

    &.skeleton--sm {
      border-radius: var(--radius-button);

      .skeleton__icon {
        width: var(--skeleton-icon-size-sm);
        height: var(--skeleton-icon-size-sm);
      }

      .skeleton__body {
        gap: 0;
      }
    }

    &.skeleton--lg {
      padding: 0;
      border-radius: 0;

      .skeleton__icon {
        width: var(--skeleton-icon-size-lg);
        height: var(--skeleton-icon-size-lg);
      }

      .skeleton__body {
        gap: var(--space-4);
      }

      .skeleton__line {
        height: calc(var(--text-body-sm) * var(--leading-body-sm));
      }

      .skeleton__line--short {
        height: calc(var(--text-caption) * var(--leading-caption));
      }
    }
  }
}

@keyframes skeleton-shimmer {
  to {
    transform: translate(100%, 100%);
  }
}
</style>
