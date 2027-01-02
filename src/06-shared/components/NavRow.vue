<script setup lang="ts">
import { computed } from 'vue'
import type { IconType } from '@/06-shared/types'
import Icon from './Icon.vue'

const props = withDefaults(defineProps<{
  label: string
  icon?: IconType
  active?: boolean
  nested?: boolean
  column?: boolean
  badgeCount?: number
  locked?: boolean
  lockReason?: string
}>(), {
  active: false,
  nested: false,
  column: false,
  badgeCount: 0,
  locked: false,
  lockReason: '',
})

const emit = defineEmits<{
  select: []
}>()

const accessibleName = computed((): string => {
  if (!props.locked || props.lockReason === '') return props.label
  return `${props.label}: ${props.lockReason}`
})

const handleSelect = (): void => {
  if (props.locked) return
  emit('select')
}
</script>

<template>
  <button
    type="button"
    class="nav-row"
    :class="{
      'nav-row--nested': props.nested,
      'nav-row--column': props.column,
      'nav-row--active': props.active,
      'nav-row--locked': props.locked,
    }"
    :aria-current="props.active ? 'page' : undefined"
    :aria-disabled="props.locked ? 'true' : undefined"
    :aria-label="props.locked ? accessibleName : undefined"
    :tabindex="props.locked ? -1 : undefined"
    @click="handleSelect"
  >
    <span v-if="$slots.leading" class="nav-row__leading">
      <slot name="leading" />
    </span>
    <span v-else-if="props.icon !== undefined" class="nav-row__cap">
      <Icon class="nav-row__icon" :type="props.icon" />
    </span>
    <span class="nav-row__label">{{ props.label }}</span>
    <span v-if="props.badgeCount > 0" class="nav-row__badge">{{ props.badgeCount }}</span>
    <span v-if="$slots.trailing" class="nav-row__trailing">
      <slot name="trailing" />
    </span>
  </button>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.nav-row {
  --nav-row-offset: calc(var(--space-12) + var(--space-2));

  position: relative;
  isolation: isolate;
  display: flex;
  align-items: center;
  width: 100%;
  height: var(--nav-row-height);
  margin: 0;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--login-text-secondary);
  font-family: inherit;
  text-align: left;
  cursor: pointer;
  transition: color var(--duration-base) var(--ease-out);

  &::before {
    position: absolute;
    z-index: -1;
    inset: 0 0 0 var(--nav-row-offset);
    border-radius: var(--radius-card);
    background: transparent;
    content: '';
    transition: background-color var(--duration-base) var(--ease-out);
  }

  &:not(.nav-row--locked):hover {
    color: var(--login-text-primary);

    &::before {
      background: var(--surface-light);
    }
  }

  &:focus-visible {
    outline: var(--focus-ring);
    outline-offset: var(--focus-ring-offset);
  }

  &--nested {
    --nav-row-offset: calc(var(--space-24) + var(--space-2));

    height: var(--nav-row-height-nested);
  }

  &--active {
    color: var(--login-text-primary);

    .nav-row__cap {
      background: var(--login-accent);
      color: var(--text-on-accent);
      box-shadow: var(--elevation-highlight), var(--elevation-small);
    }
  }

  &--locked {
    opacity: 0.4;
    cursor: default;
  }

  &--column {
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-4);
    height: auto;
    min-height: var(--nav-row-height);
    padding: var(--space-4) 0;

    &::before {
      inset: 0;
    }

    .nav-row__cap,
    .nav-row__leading,
    .nav-row__label,
    .nav-row__trailing {
      margin-left: 0;
    }

    .nav-row__badge {
      position: absolute;
      top: var(--space-2);
      right: var(--space-8);
      margin-left: 0;
    }
  }

  &__leading {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
    margin-left: var(--nav-row-offset);
  }

  &__trailing {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
    margin-left: auto;
  }

  &__cap {
    display: inline-flex;
    justify-content: center;
    align-items: center;
    flex-shrink: 0;
    width: var(--nav-cap-size);
    height: var(--nav-cap-size);
    margin-left: var(--nav-row-offset);
    border-radius: calc(var(--radius-card) + 1px);
    background: var(--surface-light);
    color: var(--login-text-secondary);
    transition: background-color var(--duration-base) var(--ease-out), color var(--duration-base) var(--ease-out), box-shadow var(--duration-base) var(--ease-out);

    .nav-row:not(.nav-row--active, .nav-row--locked):hover & {
      background: var(--surface-hover);
      color: var(--login-text-primary);
    }
  }

  &__icon {
    width: var(--icon-size);
    height: var(--icon-size);
    font-size: var(--icon-size);
  }

  &__label {
    min-width: 0;
    margin-left: calc(var(--space-12) + var(--space-2));
    overflow: hidden;
    font-size: var(--text-body-sm);
    font-weight: var(--weight-regular);
    line-height: var(--leading-button);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  &__badge {
    @include mixins.badge-count($tone: fill);

    flex-shrink: 0;
    margin-left: var(--space-8);
    font-weight: var(--weight-medium);
    line-height: var(--leading-caption);
  }
}
</style>
