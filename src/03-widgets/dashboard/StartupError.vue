<script setup lang="ts">
import { Button } from '@/06-shared'

withDefaults(defineProps<{
  message: string
  showSetup?: boolean
}>(), {
  showSetup: false,
})

const emit = defineEmits<{
  retry: []
  setup: []
}>()
</script>

<template>
  <div class="startup-error">
    <div class="startup-error__card">
      <span class="startup-error__eyebrow">Ошибка запуска</span>
      <h1 class="startup-error__title">Не удалось загрузить данные лаунчера</h1>
      <p class="startup-error__message">{{ message }}</p>
      <div class="startup-error__actions">
        <Button
          v-focus
          class="btn-primary btn-lg btn-block startup-error__retry"
          @click="emit('retry')"
        >
          Повторить
        </Button>
        <Button
          v-if="showSetup"
          class="btn-secondary btn-block"
          @click="emit('setup')"
        >
          Настроить лаунчер
        </Button>
      </div>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.startup-error {
  @include mixins.fullscreen-page;

  &__card {
    width: 100%;
    max-width: var(--page-max-width);
    padding: var(--space-32);
    background: var(--surface-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card-lg);
    box-shadow: var(--elevation-raised);
    position: relative;
    z-index: var(--z-content);
    text-align: left;
  }

  &__eyebrow {
    display: block;
    margin: 0 0 var(--space-8);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    letter-spacing: var(--tracking-caption);
    color: var(--login-text-muted);
  }

  &__title {
    margin: 0 0 var(--space-12);
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    color: var(--login-text-primary);
  }

  &__message {
    margin: 0 0 var(--space-24);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    letter-spacing: var(--tracking-body);
    color: var(--error);
    overflow-wrap: anywhere;
  }

  &__actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  &__retry {
    width: 100%;
  }
}
</style>
