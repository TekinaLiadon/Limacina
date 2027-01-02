<script setup lang="ts">
import { computed, useAttrs } from 'vue'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{
  label: string
  active?: boolean
  closable?: boolean
  disabled?: boolean
}>(), {
  closable: false,
  disabled: false,
})

const emit = defineEmits<{
  select: [event: MouseEvent]
  close: []
}>()

const attrs = useAttrs()

const buttonAttrs = computed((): Record<string, unknown> => {
  const { class: _class, style: _style, ...rest } = attrs
  return rest
})

const pressedAttr = computed((): 'true' | 'false' | undefined => {
  if (attrs.role !== undefined || attrs['aria-selected'] !== undefined) return undefined
  return props.active ? 'true' : 'false'
})

const handleSelect = (event: MouseEvent): void => {
  if (props.disabled) return
  emit('select', event)
}

const handleClose = (): void => {
  if (props.disabled) return
  emit('close')
}
</script>

<template>
  <span
    class="pill"
    :class="[
      {
        'pill--active': props.active,
        'pill--closable': props.closable,
        'pill--disabled': props.disabled,
      },
      attrs.class,
    ]"
    :style="attrs.style"
    @click="handleSelect"
  >
    <button
      :aria-pressed="pressedAttr"
      v-bind="buttonAttrs"
      type="button"
      class="pill__button"
      :disabled="props.disabled"
    >
      <span v-if="$slots.leading" class="pill__leading">
        <slot name="leading" />
      </span>
      <span class="pill__label">{{ props.label }}</span>
      <span v-if="$slots.count" class="pill__count">
        <slot name="count" />
      </span>
      <span v-if="$slots.trailing" class="pill__trailing">
        <slot name="trailing" />
      </span>
    </button>
    <button
      v-if="props.closable"
      type="button"
      class="pill__close"
      :disabled="props.disabled"
      :aria-label="`Закрыть ${props.label}`"
      @click.stop="handleClose"
    >
      <span class="pill__close-mark" aria-hidden="true">×</span>
    </button>
  </span>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.pill {
  @include mixins.text(caption, secondary);

  display: inline-flex;
  align-items: center;
  max-width: 100%;
  height: var(--control-height-xs);
  border-radius: var(--radius-pill);
  background: var(--surface-light);
  box-shadow: var(--elevation-inset);
  transition: background-color var(--duration-base) var(--ease-out), color var(--duration-base) var(--ease-out), box-shadow var(--duration-base) var(--ease-out);

  &__button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    height: 100%;
    padding: 0 var(--space-12);
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  &__leading {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }

  &__label {
    @include mixins.truncate;
  }

  &__count {
    @include mixins.badge-count;

    flex-shrink: 0;
  }

  &__trailing {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }

  &__close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--space-24);
    height: 100%;
    margin-left: calc(var(--space-2) * -1);
    padding: 0;
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: inherit;
    cursor: pointer;

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }

    &-mark {
      font-size: var(--text-body-sm);
      line-height: 1;
    }

    &:hover {
      color: var(--error);
    }
  }

  &--closable &__button {
    padding-right: var(--space-4);
  }

  &:not(.pill--disabled):hover {
    background: var(--surface-hover);
    color: var(--login-text-primary);
  }

  &--active {
    background: var(--surface-active);
    color: var(--login-text-primary);

    .pill__count {
      background: var(--surface-light);
      color: var(--login-text-primary);
    }
  }

  &--disabled {
    opacity: 0.5;
    cursor: not-allowed;

    .pill__button,
    .pill__close {
      cursor: not-allowed;
    }
  }
}
</style>
