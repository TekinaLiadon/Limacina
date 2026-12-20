<script setup lang="ts">
import { computed } from 'vue'
import {
  Button,
  PopupShell,
  ProgressBar,
  type IntegrityReport,
  type StepProgressItem,
} from '@/06-shared'
import StepProgress from '@/03-widgets/tabs/login/StepProgress.vue'
import SettingsRow from './SettingsRow.vue'


const props = defineProps<{
  isChecking: boolean
  isCheckingNow: boolean
  isPopupHidden: boolean
  steps: StepProgressItem[]
  progress: number
  report: IntegrityReport | null
  errorMessage: string
  hasErrors: boolean
  isClean: boolean
  resultText: string
}>()

const emit = defineEmits<{
  check: []
  close: []
}>()

const isPopupVisible = computed((): boolean => !props.isPopupHidden && (props.isChecking || props.report !== null || props.errorMessage !== ''))

const failedCount = computed((): number => props.report?.failed.length ?? 0)
</script>

<template>
  <SettingsRow
    label="Целостность файлов"
    hint="Сверяет файлы профиля с манифестом и восстанавливает повреждённые"
  >
    <template #default="{ labelId }">
      <Button
        class="btn-secondary integrity-check__btn"
        :is-disabled="isChecking"
        :is-loading="isChecking"
        :aria-labelledby="labelId"
        @click="emit('check')"
      >
        Проверить
      </Button>
    </template>
  </SettingsRow>

  <PopupShell
    :visible="isPopupVisible"
    title="Проверка целостности файлов"
    panel-class="integrity-popup"
    @close="emit('close')"
  >
    <template v-if="isCheckingNow">
      <ProgressBar :progress="progress" aria-label="Проверка файлов" />
      <div class="integrity-popup__steps">
        <StepProgress :steps="steps" />
      </div>
    </template>

    <template v-else>
      <div v-if="steps.length" class="integrity-popup__steps">
        <StepProgress :steps="steps" />
      </div>
      <div v-if="errorMessage" class="integrity-popup__error" role="alert">{{ errorMessage }}</div>
      <div v-if="hasErrors" class="integrity-popup__summary integrity-popup__summary--error">
        Не удалось восстановить файлы: {{ failedCount }}
      </div>
      <div v-else-if="report && report.repaired > 0" class="integrity-popup__summary integrity-popup__summary--restored">
        Файлы восстановлены
      </div>
      <div v-else-if="isClean" class="integrity-popup__summary integrity-popup__summary--ok">
        Все файлы в порядке
      </div>
      <div v-else-if="report" class="integrity-popup__summary">
        Файлы восстановлены
      </div>
      <p v-if="resultText" class="integrity-popup__stats">{{ resultText }}</p>
      <ul v-if="hasErrors" class="integrity-popup__failed">
        <li v-for="file in report?.failed" :key="file">{{ file }}</li>
      </ul>
    </template>

    <div class="integrity-popup__actions">
      <Button
        class="btn-secondary integrity-popup__btn"
        :is-disabled="isCheckingNow"
        @click="emit('check')"
      >
        Проверить снова
      </Button>
      <Button v-focus class="btn-primary integrity-popup__btn" @click="emit('close')">
        Закрыть
      </Button>
    </div>
  </PopupShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.integrity-popup {
  --integrity-popup-width: 520px;
  --integrity-popup-height: 470px;

  @include mixins.popup-card(var(--integrity-popup-width));

  display: flex;
  flex-direction: column;
  gap: var(--space-20);
  max-height: min(var(--integrity-popup-height), var(--integrity-popup-max-height));
  overflow-y: auto;

  &__steps {
    max-height: var(--integrity-steps-max-height);
    overflow-y: auto;
  }

  &__summary {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    text-align: center;

    &--ok {
      color: var(--login-text-primary);
    }

    &--restored {
      color: var(--success);
    }

    &--error {
      color: var(--error);
    }
  }

  &__stats {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-secondary);
    text-align: center;
  }

  &__error {
    @include mixins.error-box;
  }

  &__failed {
    margin: 0;
    padding: 0 0 0 var(--space-16);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    font-family: var(--font-mono);
    font-size: var(--text-caption);
    color: var(--login-text-muted);
    word-break: break-all;
  }

  @include mixins.popup-actions('&__btn');
}

.settings-row__field > .integrity-check__btn {
  flex: 0 0 auto;
  margin-left: auto;
}
</style>
