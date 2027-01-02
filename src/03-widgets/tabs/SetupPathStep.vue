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
@use '@/01-app/assets/mixins';

.setup-path-step {
  display: flex;
  flex-direction: column;
  text-align: left;

  &__eyebrow {
    @include mixins.section-eyebrow;
  }

  &__title {
    @include mixins.text(title, primary);

    margin-bottom: var(--space-12);
  }

  &__description {
    @include mixins.text(body-sm, muted);

    margin-bottom: var(--space-24);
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
    @include mixins.field-hint(error);

    margin-top: var(--space-8);
  }

  &__preview {
    @include mixins.subtle-card(var(--pad-control));

    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-height: var(--settings-row-height);
    margin-top: var(--space-20);
  }

  &__preview-label {
    @include mixins.text(caption, muted);

    display: block;
  }

  &__preview-path {
    @include mixins.text(mono, secondary);

    display: block;
    overflow-wrap: anywhere;
  }

  &__save {
    width: 100%;
    margin-top: var(--space-20);
  }
}
</style>
