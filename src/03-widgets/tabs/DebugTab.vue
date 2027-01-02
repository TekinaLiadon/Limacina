<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useDebugConsole, useKillGame } from '@/04-features'
import { Button, Checkbox, Icon, Input, formatCount, type PluralForms } from '@/06-shared'
import DebugLogList from './DebugLogList.vue'
import DebugSessionTabs from './DebugSessionTabs.vue'

const { logs, sessionTabs, activeSession, activeLogs, filteredLogs, searchQuery, onlyErrors, linesCount, streamError, startConsoleStream, handleCopy, closeSession } = useDebugConsole()
const { isGameRunning, isKilling, killGame } = useKillGame()

const LINE_FORMS: PluralForms = { one: 'строка', few: 'строки', many: 'строк' }

const logList = ref<InstanceType<typeof DebugLogList> | null>(null)
const isAutoScroll = computed((): boolean => logList.value?.isAutoScroll ?? true)

const selectSession = (session: string | null): void => {
  activeSession.value = session
}

const enableAutoScroll = (): void => {
  logList.value?.enableAutoScroll()
}

const isRetrying = ref<boolean>(false)
const lastStreamError = ref<string>('')

watch(streamError, (value: string): void => {
  if (value !== '') lastStreamError.value = value
})

const visibleStreamError = computed((): string => {
  if (streamError.value !== '') return streamError.value
  return isRetrying.value ? lastStreamError.value : ''
})

const retryStream = async (): Promise<void> => {
  if (isRetrying.value) return
  if (streamError.value !== '') lastStreamError.value = streamError.value
  isRetrying.value = true
  try {
    await startConsoleStream()
  } finally {
    isRetrying.value = false
  }
}
</script>

<template>
  <div class="debug-tab">
    <header class="debug-tab__header">
      <h2 class="debug-tab__title">Дебаг</h2>
      <p class="debug-tab__subtitle">Логи лаунчера и игры по потокам</p>
    </header>

    <div class="debug-tab__toolbar">
      <DebugSessionTabs
        :tabs="sessionTabs"
        :active-session="activeSession"
        @select="selectSession"
        @close="closeSession"
      />

      <div class="debug-tab__search" role="search" aria-label="Поиск по логам">
        <span class="debug-tab__search-icon" aria-hidden="true">
          <Icon type="search" />
        </span>
        <Input
          v-model="searchQuery"
          class="debug-tab__search-input"
          placeholder="Поиск по логам"
          aria-label="Поиск по логам"
        />
      </div>

      <Checkbox
        v-model="onlyErrors"
        class="debug-tab__errors-toggle"
        label="Только ошибки"
      />
    </div>

    <div v-if="visibleStreamError" class="debug-tab__stream-error" role="alert">
      <p class="debug-tab__stream-error-text">Стриминг логов недоступен: {{ visibleStreamError }}</p>
      <Button
        class="btn-secondary btn-sm debug-tab__stream-error-action"
        :is-loading="isRetrying"
        :is-disabled="isRetrying"
        @click="retryStream"
      >
        Повторить
      </Button>
    </div>

    <DebugLogList
      ref="logList"
      :logs="logs"
      :active-logs="activeLogs"
      :filtered-logs="filteredLogs"
      :active-session="activeSession"
    />

    <div class="debug-tab__actions">
      <div class="debug-tab__actions-left">
        <Button
          class="btn-quiet btn-sm debug-tab__autoscroll"
          :class="isAutoScroll ? undefined : 'debug-tab__autoscroll--off'"
          :is-disabled="filteredLogs.length === 0"
          :aria-pressed="isAutoScroll"
          @click="enableAutoScroll"
        >
          <Icon type="chevron-down" class="debug-tab__autoscroll-icon" />
          К последней строке
        </Button>
        <span class="debug-tab__count">{{ formatCount(linesCount, LINE_FORMS) }}</span>
      </div>
      <div class="debug-tab__actions-right">
        <Button
          class="btn-secondary btn-sm debug-tab__copy-btn"
          :is-disabled="filteredLogs.length === 0"
          @click="handleCopy"
        >
          <Icon type="copy" class="btn__icon" />
          Копировать
        </Button>
        <Button
          class="btn-danger btn-sm debug-tab__kill-btn"
          :is-loading="isKilling"
          :is-disabled="!isGameRunning || isKilling"
          @click="killGame"
        >
          <Icon type="stop" class="btn__icon" />
          {{ isKilling ? 'Завершаем...' : 'Убить процесс' }}
        </Button>
      </div>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';
@use '@/01-app/assets/mixins';

.debug-tab {
  @include mixins.page-scaffold(none);

  gap: var(--element-gap);
  overflow: hidden;
  text-align: left;

  &__header {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  &__title {
    @include mixins.text(title, primary);
  }

  &__subtitle {
    @include mixins.text(body-sm, muted);
  }

  &__toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8) var(--space-12);
  }

  &__search {
    position: relative;
    flex: 0 1 var(--filter-control-width);
    width: var(--filter-control-width);
    min-width: 0;
  }

  &__search-icon {
    @include mixins.search-field-icon;
  }

  &__search-input {
    @include mixins.search-field-input;
  }

  &__errors-toggle {
    flex-shrink: 0;
  }

  &__stream-error {
    @include mixins.notice(error);

    gap: var(--space-12);
  }

  &__stream-error-action {
    margin-left: auto;
    flex-shrink: 0;
  }

  &__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-8) var(--space-12);
  }

  &__actions-left,
  &__actions-right {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8);
    min-width: 0;
  }

  &__autoscroll {
    flex-shrink: 0;

    &--off {
      color: var(--login-text-muted);
    }
  }

  &__autoscroll-icon {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
  }

  &__count {
    @include mixins.text(caption, muted);

    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  @include breakpoints.media-under-sm {
    &__toolbar {
      gap: var(--space-8);
    }

    &__search {
      flex: 1 1 100%;
      width: 100%;
    }

    &__actions {
      gap: var(--space-8);
    }
  }
}
</style>
