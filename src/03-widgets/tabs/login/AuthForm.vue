<script setup lang="ts">
import { computed } from 'vue'
import { Button, Input } from '@/06-shared'

const props = withDefaults(defineProps<{
  username: string
  password: string
  submitLabel: string
  isLoading: boolean
  isDisabled: boolean
  isBack?: boolean
  hidePassword?: boolean
  errorMessage?: string
  usernamePlaceholder?: string
  passwordPlaceholder?: string
  usernameList?: string[]
  usernameHint?: string
  passwordHint?: string
}>(), {
  isBack: false,
  hidePassword: false,
  errorMessage: '',
  usernamePlaceholder: '',
  passwordPlaceholder: '',
  usernameList: () => [],
  usernameHint: '',
  passwordHint: '',
})

const emit = defineEmits<{
  'update:username': [value: string]
  'update:password': [value: string]
  'submit': []
  'back': []
}>()

const usernameLabel = computed((): string => props.usernamePlaceholder || 'Никнейм')
const passwordLabel = computed((): string => props.passwordPlaceholder || 'Пароль')

const handleSubmit = (): void => {
  if (props.isLoading || props.isDisabled) return
  emit('submit')
}
</script>

<template>
  <form class="auth-form" @submit.prevent="handleSubmit">
    <div class="auth-form__head">
      <h1 class="auth-form__title">Вход</h1>
      <p class="auth-form__subtitle">Войдите в аккаунт, чтобы играть на сервере</p>
    </div>

    <slot name="tabs" />

    <div class="auth-form__field">
      <Input
          :model-value="username"
          @update:model-value="emit('update:username', $event)"
          :label="usernameLabel"
          :list="usernameList ?? []"
          :disabled="isLoading"
      />
      <span v-if="usernameHint" class="auth-form__hint">{{ usernameHint }}</span>
    </div>

    <div v-if="!hidePassword" class="auth-form__field">
      <Input
          :model-value="password"
          @update:model-value="emit('update:password', $event)"
          :label="passwordLabel"
          type="password"
          :disabled="isLoading"
      />
      <span v-if="passwordHint" class="auth-form__hint">{{ passwordHint }}</span>
    </div>

    <slot/>

    <p v-if="errorMessage" class="auth-form__error" role="status" aria-live="polite">
      {{ errorMessage }}
    </p>

    <div class="auth-form__actions">
      <Button
          class="btn-primary btn-lg btn-block"
          type="submit"
          :is-loading="isLoading"
          :is-disabled="isDisabled"
      >
        {{ submitLabel }}
      </Button>
      <Button
          v-if="isBack"
          class="btn-quiet btn-block auth-form__back-btn"
          @click="emit('back')"
      >
        Назад к аккаунтам
      </Button>
    </div>
  </form>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.auth-form {
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 340px;
  text-align: left;

  &__head {
    display: flex;
    flex-direction: column;
    gap: calc(var(--space-4) + var(--space-2));
  }

  &__title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    color: var(--login-text-primary);
  }

  &__subtitle {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-button);
    color: var(--login-text-muted);
  }

  &__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin-top: var(--space-20);
  }

  &__field + &__field {
    margin-top: var(--space-12);
  }

  &__hint {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    text-align: left;
    color: var(--error);
  }

  &__error {
    @include mixins.error-box;

    margin: var(--space-12) 0 0;
  }

  &__actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    margin-top: calc(var(--space-12) + var(--space-2));
  }

  &__back-btn {
    min-height: var(--control-height);
  }
}
</style>
