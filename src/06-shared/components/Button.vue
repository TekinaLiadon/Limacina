<script setup lang="ts">
const props = withDefaults(defineProps<{
  isDisabled?: boolean
  isLoading?: boolean
  type?: 'button' | 'submit'
}>(), {
  type: 'button',
})

</script>

<template>
  <button
    class="btn"
    :class="{
      disabled: props.isDisabled || props.isLoading,
      loading: props.isLoading,
    }"
    :aria-busy="props.isLoading"
    :type="props.type"
    :disabled="props.isDisabled || props.isLoading"
  >
    <span v-if="isLoading" class="btn__spinner" aria-hidden="true" />
    <slot></slot>
  </button>
</template>

<style lang="scss">
$other-variants: '.btn-secondary, .btn-quiet, .btn-danger';

.btn {
  display: inline-flex;
  justify-content: center;
  align-items: center;
  gap: calc(var(--space-8) + 1px);
  padding: 0 calc(var(--space-16) + var(--space-2));
  height: var(--control-height);
  border: none;
  border-radius: var(--radius-input);
  background: transparent;
  font-family: inherit;
  font-size: var(--text-body-sm);
  line-height: var(--leading-body-sm);
  font-weight: var(--weight-medium);
  letter-spacing: normal;
  text-transform: none;
  cursor: pointer;
  transition: background-color var(--duration-base) var(--ease-out), box-shadow var(--duration-base) var(--ease-out), color var(--duration-base) var(--ease-out), transform var(--duration-fast) var(--ease-out);

  &:focus-visible {
    outline: var(--focus-ring);
    outline-offset: var(--focus-ring-offset);
  }

  &:active:not(.disabled) {
    transform: scale(0.98);
  }

  &.disabled {
    opacity: 0.5;
    pointer-events: none;
  }

  &__spinner {
    width: var(--spinner-size);
    height: var(--spinner-size);
    flex-shrink: 0;
    border-radius: 50%;
    border: var(--spinner-border-width) solid currentcolor;
    border-top-color: transparent;
    animation: btn-spin var(--duration-spin) linear infinite;
  }

  & .btn__icon {
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
    flex-shrink: 0;
  }

  &.btn-sm {
    height: var(--control-height-sm);
    padding-inline: var(--space-12);

    .btn__icon {
      width: 16px;
      height: 16px;
    }
  }

  &.btn-lg {
    height: var(--control-height-lg);
    padding-inline: calc(var(--space-20) + var(--space-2));
    font-size: var(--text-button-lg);
    line-height: var(--leading-button-lg);
  }

  &:not(#{$other-variants}) {
    padding-inline: calc(var(--space-20) + var(--space-2));
    border-radius: var(--radius-pill);
    background: var(--login-accent);
    color: var(--text-on-accent);
    box-shadow: var(--elevation-inset);
    font-weight: var(--weight-semibold);

    &:hover {
      background: var(--login-accent-hover);
    }

    &:active {
      background: var(--login-accent);
      box-shadow: var(--elevation-inset), inset 0 2px 4px var(--overlay);
    }
  }

  &.btn-secondary {
    background: var(--surface-input);
    color: var(--login-text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);

    &:hover {
      background: var(--surface-hover);
    }

    &:active {
      background: var(--surface-active);
      box-shadow: inset 0 0 0 1px var(--border-strong), inset 0 2px 4px var(--overlay);
    }
  }

  &.btn-quiet {
    background: transparent;
    color: var(--login-text-secondary);

    &:hover {
      background: var(--surface-light);
      color: var(--login-text-primary);
    }

    &:active {
      background: var(--surface-hover);
      color: var(--login-text-primary);
    }
  }

  &.btn-danger {
    background: var(--delete-bg);
    color: var(--delete-text);
    box-shadow: inset 0 0 0 1px var(--delete-border);

    &:hover {
      box-shadow: inset 0 0 0 1px var(--delete-text);
    }

    &:active {
      box-shadow: inset 0 0 0 1px var(--delete-border);
    }
  }

  &.btn-block {
    width: 100%;
  }

  &:not(#{$other-variants}).btn-sm {
    padding-inline: var(--space-16);
  }

  &:not(#{$other-variants}).btn-lg {
    padding-inline: calc(var(--space-24) + var(--space-2));
    font-weight: var(--weight-medium);
  }
}

@keyframes btn-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
