<script setup lang="ts">
import { useId } from 'vue'
import { Button } from '@/06-shared'

const props = withDefaults(defineProps<{
  title: string
  subtitle: string
  submitLabel: string
  isSubmitting: boolean
  isValid: boolean
  errorMessage: string
  canGoBack?: boolean
}>(), {
  canGoBack: false,
})

const emit = defineEmits<{
  submit: []
  back: []
}>()

const titleId = useId()

const handleSubmit = (): void => {
  if (props.isSubmitting || !props.isValid) return
  emit('submit')
}
</script>

<template>
  <form
    class="profile-form"
    role="group"
    :aria-labelledby="titleId"
    @submit.prevent="handleSubmit"
  >
    <div class="profile-form__head">
      <h3 :id="titleId" class="profile-form__title">{{ title }}</h3>
      <p class="profile-form__subtitle">{{ subtitle }}</p>
    </div>

    <div class="profile-form__body">
      <slot />
    </div>

    <div class="profile-form__footer">
      <p v-if="errorMessage" class="profile-form__error" role="status" aria-live="polite">
        {{ errorMessage }}
      </p>
      <div class="profile-form__actions">
        <Button
          v-if="canGoBack"
          class="btn-quiet profile-form__back"
          type="button"
          @click="emit('back')"
        >Назад</Button>
        <Button
          class="btn-primary profile-form__submit"
          type="submit"
          :is-loading="isSubmitting"
          :is-disabled="!isValid"
        >
          {{ submitLabel }}
        </Button>
      </div>
    </div>
  </form>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.profile-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-20);
  width: 100%;
  max-width: 520px;
  padding: var(--space-24);
  background: var(--surface-card);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-card);
  box-shadow: var(--elevation-card);
  text-align: left;

  &__head {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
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
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
  }

  &__body {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: var(--space-12);
    min-width: 0;
  }

  &__footer {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    margin-top: auto;
    padding-top: var(--space-16);
    border-top: 1px solid var(--border-subtle);
  }

  &__error {
    @include mixins.error-box;

    margin: 0;
  }

  &__actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
  }

  &__submit {
    margin-left: auto;
  }
}
</style>
