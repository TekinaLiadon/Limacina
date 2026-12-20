<script setup lang="ts">
import type { NotificationTone } from '@/06-shared/types'

const props = withDefaults(defineProps<{
  message: string
  visible: boolean
  tone?: NotificationTone
}>(), {
  tone: 'neutral',
})
</script>

<template>
  <Teleport to="body">
    <Transition name="push-notification">
      <div
        v-if="props.visible"
        class="push-notification"
        :class="`push-notification--${props.tone}`"
        role="status"
        aria-live="polite"
      >
        <span
          v-if="props.tone !== 'neutral'"
          class="push-notification__glyph"
          aria-hidden="true"
        />
        <span class="push-notification__text">{{ props.message }}</span>
      </div>
    </Transition>
  </Teleport>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.push-notification {
  position: fixed;
  top: var(--notification-offset-top);
  right: var(--notification-offset-right);
  z-index: var(--z-notification);
  display: flex;
  align-items: center;
  gap: calc(var(--space-8) + var(--space-2));
  min-height: var(--control-height-lg);
  max-width: var(--notification-max-width);
  padding: 0 var(--space-16);
  background: var(--surface-card);
  border-radius: var(--radius-card);
  box-shadow: var(--elevation-raised), inset 0 0 0 1px var(--border-subtle);

  &__glyph {
    @include mixins.status-glyph(info, var(--icon-size));

    color: var(--accent-text);
  }

  &__text {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
    overflow-wrap: anywhere;
  }

  &--success &__glyph {
    @include mixins.status-glyph(check, var(--icon-size));

    color: var(--success);
  }

  &--error &__glyph {
    @include mixins.status-glyph(alert, var(--icon-size));

    color: var(--error);
  }
}

.push-notification-enter-active,
.push-notification-leave-active {
  transition: opacity var(--duration-base) var(--ease-out), transform var(--duration-base) var(--ease-out);
}

.push-notification-enter-from,
.push-notification-leave-to {
  opacity: 0;
  transform: translateX(var(--space-20));
}
</style>
