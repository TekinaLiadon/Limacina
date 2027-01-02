<script setup lang="ts">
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
  usernameLabel?: string
  usernameList?: string[]
  usernameHint?: string
  passwordHint?: string
}>(), {
  isBack: false,
  hidePassword: false,
  errorMessage: '',
  usernameLabel: 'Никнейм',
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

    <Input
      class="auth-form__field"
      :model-value="username"
      :label="props.usernameLabel ?? 'Никнейм'"
      :list="usernameList ?? []"
      :disabled="isLoading"
      :hint="usernameHint ?? ''"
      :invalid="(usernameHint ?? '') !== ''"
      @update:model-value="emit('update:username', $event)"
    />

    <Input
      v-if="!hidePassword"
      class="auth-form__field"
      :model-value="password"
      label="Пароль"
      type="password"
      :disabled="isLoading"
      :hint="passwordHint ?? ''"
      :invalid="(passwordHint ?? '') !== ''"
      @update:model-value="emit('update:password', $event)"
    />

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
    @include mixins.title-typography(true);
  }

  &__subtitle {
    @include mixins.text(body-sm, muted);
  }

  &__field {
    margin-top: var(--space-20);

    & + & {
      margin-top: var(--space-12);
    }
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
