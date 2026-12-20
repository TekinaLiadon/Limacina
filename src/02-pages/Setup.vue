<script setup lang="ts">
import { AddProfileTab, SetupPathStep } from '@/03-widgets'
import { useOfflineSetup } from '@/04-features'

const { step, needsProfile } = useOfflineSetup()
</script>

<template>
  <div class="setup-screen">
    <div class="setup-screen__container">
      <ol v-if="needsProfile" class="setup-screen__steps" aria-label="Шаги первого запуска">
        <li
          class="setup-screen__step"
          :class="{ 'setup-screen__step--active': step === 1 }"
          :aria-current="step === 1 ? 'step' : undefined"
        >
          <span class="setup-screen__step-label">Папка установки</span>
          <svg
            class="setup-screen__arrow"
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            aria-hidden="true"
          >
            <path
              d="M4.5 12L19 12M13.5 6.5L19 12L13.5 17.5"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </li>
        <li
          class="setup-screen__step"
          :class="{ 'setup-screen__step--active': step === 2 }"
          :aria-current="step === 2 ? 'step' : undefined"
        >
          <span class="setup-screen__step-label">Добавить профиль</span>
        </li>
      </ol>

      <div class="setup-screen__card">
        <SetupPathStep v-if="step === 1" />
        <AddProfileTab v-else embedded />
      </div>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.setup-screen {
  @include mixins.fullscreen-page;

  &__container {
    width: 100%;
    max-width: var(--page-max-width);
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    position: relative;
    z-index: var(--z-content);
  }

  &__steps {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  &__step {
    display: inline-flex;
    align-items: center;
    gap: var(--space-12);
    min-width: 0;
    font-size: var(--text-button);
    line-height: var(--leading-button);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-body);
    color: var(--login-text-muted);

    &--active {
      color: var(--login-text-primary);
    }
  }

  &__step-label {
    overflow-wrap: anywhere;
  }

  &__arrow {
    width: var(--space-16);
    height: var(--space-16);
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__card {
    width: 100%;
    max-width: var(--page-max-width);
    padding: var(--space-32);
    background: var(--surface-card);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card-lg);
    box-shadow: var(--elevation-raised);
    text-align: left;
  }
}
</style>
