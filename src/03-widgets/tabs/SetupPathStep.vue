<script setup lang="ts">
import { ref, useId } from 'vue'
import { Button, Input, getErrorMessage, reportError } from '@/06-shared'
import { useSetup } from '@/04-features'

const {
  selectedPath,
  isLoading,
  fullDisplayPath,
  selectFolder,
  save,
} = useSetup()

const errorId = useId()
const selectError = ref<string>('')

const handleBrowse = async (): Promise<void> => {
  selectError.value = ''
  try {
    await selectFolder()
  } catch (e: unknown) {
    reportError('Не удалось выбрать папку', e)
    selectError.value = getErrorMessage(e)
  }
}
</script>

<template>
  <div class="setup-path-step">
    <span class="setup-path-step__eyebrow">Первый запуск</span>
    <h1 class="setup-path-step__title">Настройка лаунчера</h1>
    <p class="setup-path-step__description">Укажите папку для хранения файлов лаунчера</p>

    <div class="setup-path-step__field">
      <Input
        v-model="selectedPath"
        class="setup-path-step__input"
        :aria-describedby="selectError ? errorId : undefined"
        label="Папка установки"
        placeholder="Выберите папку"
        readonly
        :invalid="selectError !== ''"
      />
      <Button class="btn-secondary setup-path-step__browse" @click="handleBrowse">
        Обзор
      </Button>
    </div>

    <p
      v-if="selectError"
      :id="errorId"
      class="setup-path-step__error"
      role="status"
      aria-live="polite"
    >
      {{ selectError }}
    </p>

    <div v-if="fullDisplayPath" class="setup-path-step__preview">
      <span class="setup-path-step__preview-label">Путь установки</span>
      <span class="setup-path-step__preview-path">{{ fullDisplayPath }}</span>
    </div>

    <Button
      class="btn-primary btn-lg btn-block setup-path-step__save"
      :is-loading="isLoading"
      :is-disabled="isLoading || !selectedPath"
      @click="save"
    >
      Сохранить
    </Button>
  </div>
</template>

<style lang="scss">
.setup-path-step {
  display: flex;
  flex-direction: column;
  text-align: left;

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

  &__description {
    margin: 0 0 var(--space-24);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    letter-spacing: var(--tracking-body);
    color: var(--login-text-muted);
  }

  &__field {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: var(--space-24);
  }

  &__input {
    flex: 1 1 0;
    min-width: 0;

    .input__label {
      position: absolute;
      width: 1px;
      height: 1px;
      margin: -1px;
      padding: 0;
      overflow: hidden;
      border: 0;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }

  &__browse {
    flex: 0 0 84px;
    width: 84px;
    min-width: 84px;
    height: var(--control-height);
  }

  &__error {
    margin: var(--space-8) 0 0;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    letter-spacing: var(--tracking-caption);
    color: var(--error);
    overflow-wrap: anywhere;
    text-align: left;
  }

  &__preview {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-height: var(--settings-row-height);
    margin-top: var(--space-20);
    padding: calc(var(--space-8) + var(--space-2)) var(--space-16);
    background: var(--surface-subtle);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card);
  }

  &__preview-label {
    display: block;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    letter-spacing: var(--tracking-caption);
    color: var(--login-text-muted);
  }

  &__preview-path {
    display: block;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: var(--text-mono);
    line-height: var(--leading-mono);
    letter-spacing: normal;
    color: var(--login-text-secondary);
  }

  &__save {
    width: 100%;
    margin-top: var(--space-20);
  }
}
</style>
