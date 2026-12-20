<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch, type ComponentPublicInstance } from 'vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { parseLogLine, useDebugConsole, useKillGame, type LogLineParts } from '@/04-features'
import { Button, Checkbox, Icon, Input, formatCount, useRovingTabs, type PluralForms } from '@/06-shared'

interface DebugRow {
  parts: LogLineParts
  isError: boolean
}

interface EmptyStateText {
  title: string
  description: string
}

interface SessionTabOption {
  key: string
  label: string
  session: string | null
  isClosable: boolean
}

const { logs, sessionTabs, activeSession, activeLogs, filteredLogs, searchQuery, onlyErrors, linesCount, streamError, startConsoleStream, handleCopy, closeSession } = useDebugConsole()
const { isGameRunning, isKilling, killGame } = useKillGame()

const ALL_SESSION_KEY = 'all'
const SESSION_TAB_PREFIX = 'session:'

const sessionTabKey = (session: string | null): string => (session === null ? ALL_SESSION_KEY : `${SESSION_TAB_PREFIX}${session}`)

const sessionTabId = (key: string): string => `debug-session-tab-${encodeURIComponent(key)}`

const sessionTabItems = computed((): SessionTabOption[] => [
  { key: ALL_SESSION_KEY, label: 'Все', session: null, isClosable: false },
  ...sessionTabs.value.map((session): SessionTabOption => ({
    key: sessionTabKey(session.name),
    label: session.name,
    session: session.name,
    isClosable: !session.isLive,
  })),
])

const selectSessionTab = (key: string): void => {
  const item = sessionTabItems.value.find((tab) => tab.key === key)
  if (!item) return
  activeSession.value = item.session
}

const closeSessionTab = (tab: SessionTabOption): void => {
  if (tab.session === null) return
  closeSession(tab.session)
}

const { handleKeydown: handleSessionTabsKeydown } = useRovingTabs<string>({
  tabs: (): SessionTabOption[] => sessionTabItems.value,
  isActive: (key: string): boolean => key === sessionTabKey(activeSession.value),
  tabId: sessionTabId,
  select: selectSessionTab,
})

const LINE_FORMS: PluralForms = { one: 'строка', few: 'строки', many: 'строк' }

const rows = computed((): DebugRow[] => filteredLogs.value.map((log): DebugRow => {
  const parts: LogLineParts = parseLogLine(log.line)
  return { parts, isError: log.isError || parts.level === 'ERROR' }
}))

const rowAt = (index: number): DebugRow | undefined => rows.value[index]

const emptyStateText = computed((): EmptyStateText => {
  if (filteredLogs.value.length > 0) return { title: '', description: '' }
  if (logs.value.length === 0) {
    return {
      title: 'Логов пока нет',
      description: 'Строки появятся, когда лаунчер или игра что-нибудь запишут',
    }
  }
  if (activeLogs.value.length === 0) {
    return activeSession.value === null
      ? { title: 'Логов пока нет', description: 'Строки появятся, когда лаунчер или игра что-нибудь запишут' }
      : { title: 'В этой сессии пока нет логов', description: '' }
  }
  return { title: 'Под фильтр ничего не подошло', description: '' }
})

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

const parentRef = ref<HTMLDivElement | null>(null)
const isAutoScroll = ref<boolean>(true)
const BOTTOM_THRESHOLD = 40

const virtualizer = useVirtualizer(
  computed(() => ({
    count: rows.value.length,
    getScrollElement: () => parentRef.value,
    estimateSize: () => 22,
    measureElement: (el: HTMLElement): number => el.getBoundingClientRect().height,
    overscan: 50,
    anchorTo: 'end',
  })),
)

const measureRow = (el: Element | ComponentPublicInstance | null): void => {
  if (el instanceof HTMLElement) virtualizer.value.measureElement(el)
}

const scrollToBottom = (): void => {
  const lastIndex = rows.value.length - 1
  if (lastIndex < 0) return
  virtualizer.value.scrollToIndex(lastIndex, { align: 'end', behavior: 'instant' })
}

const enableAutoScroll = (): void => {
  if (rows.value.length === 0) return
  isAutoScroll.value = true
  scrollToBottom()
}

const onScroll = (): void => {
  const el = parentRef.value
  if (!el) return
  const distanceToBottom = el.scrollHeight - el.scrollTop - el.clientHeight
  isAutoScroll.value = distanceToBottom < BOTTOM_THRESHOLD
}

onMounted((): void => {
  void nextTick().then(() => scrollToBottom())
})

watch(() => filteredLogs.value.length, async (): Promise<void> => {
  if (!isAutoScroll.value) return
  await nextTick()
  scrollToBottom()
})
</script>

<template>
  <div class="debug-tab">
    <header class="debug-tab__header">
      <h2 class="debug-tab__title">Дебаг</h2>
      <p class="debug-tab__subtitle">Логи лаунчера и игры по потокам</p>
    </header>

    <div class="debug-tab__toolbar">
      <div
        class="debug-tab__sessions"
        role="tablist"
        aria-label="Потоки консоли"
        @keydown="handleSessionTabsKeydown"
      >
        <div
          v-for="tab in sessionTabItems"
          :key="tab.key"
          class="debug-tab__chip"
          :class="{
            'debug-tab__chip--active': activeSession === tab.session,
            'debug-tab__chip--closable': tab.isClosable,
          }"
        >
          <button
            :id="sessionTabId(tab.key)"
            type="button"
            role="tab"
            class="debug-tab__chip-label"
            :aria-selected="activeSession === tab.session"
            :tabindex="activeSession === tab.session ? 0 : -1"
            @click="selectSessionTab(tab.key)"
          >{{ tab.label }}</button>
          <button
            v-if="tab.isClosable"
            type="button"
            class="debug-tab__chip-close"
            :aria-label="`Закрыть лог сессии ${tab.label}`"
            @click="closeSessionTab(tab)"
          >
            <svg viewBox="0 0 12 12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
              <path d="M3 3l6 6M9 3l-6 6" />
            </svg>
          </button>
        </div>
      </div>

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

    <div class="debug-tab__log">
      <div
        v-if="filteredLogs.length > 0"
        ref="parentRef"
        class="debug-tab__scroll"
        role="log"
        tabindex="0"
        @scroll.passive="onScroll"
      >
        <div
          class="debug-tab__viewport"
          :style="{ height: `${virtualizer.getTotalSize()}px` }"
        >
          <div
            v-for="row in virtualizer.getVirtualItems()"
            :key="row.index"
            :data-index="row.index"
            :ref="measureRow"
            :style="{ transform: `translateY(${row.start}px)` }"
            class="debug-tab__line"
            :class="{ 'debug-tab__line--error': rowAt(row.index)?.isError ?? false }"
          >
            <span v-if="rowAt(row.index)?.parts.time" class="debug-tab__time">{{ rowAt(row.index)?.parts.time }}</span>
            <span
              v-if="rowAt(row.index)?.parts.level"
              class="debug-tab__level"
              :class="{ 'debug-tab__level--warn': rowAt(row.index)?.parts.level === 'WARN' }"
            >{{ rowAt(row.index)?.parts.level }}</span>
            <span class="debug-tab__text">{{ rowAt(row.index)?.parts.text }}</span>
          </div>
        </div>
      </div>
      <div v-else class="debug-tab__empty">
        <p class="debug-tab__empty-title">{{ emptyStateText.title }}</p>
        <p v-if="emptyStateText.description" class="debug-tab__empty-text">{{ emptyStateText.description }}</p>
      </div>
    </div>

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
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__subtitle {
    margin: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
  }

  &__toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8) var(--space-12);
  }

  &__sessions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8);
    min-width: 0;
  }

  &__chip {
    display: inline-flex;
    align-items: center;
    height: var(--control-height-sm);
    border-radius: var(--radius-pill);
    background: var(--surface-light);
    box-shadow: inset 0 0 0 1px var(--border-subtle);
    color: var(--login-text-secondary);
    transition: background-color var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out);

    &:hover {
      background: var(--surface-hover);
      color: var(--login-text-primary);
    }

    &--active {
      background: var(--surface-active);
      color: var(--login-text-primary);
    }
  }

  &__chip-label {
    height: 100%;
    padding: 0 var(--space-12);
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: inherit;
    font-family: inherit;
    font-size: var(--text-button);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }
  }

  &__chip--closable &__chip-label {
    padding-right: var(--space-4);
  }

  &__chip-close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--space-24);
    height: 100%;
    padding: 0;
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: inherit;
    cursor: pointer;

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }

    &:hover {
      color: var(--error);
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }
  }

  &__search {
    position: relative;
    flex: 0 1 var(--filter-control-width);
    width: var(--filter-control-width);
    min-width: 0;
  }

  &__search-icon {
    position: absolute;
    top: 50%;
    left: var(--space-12);
    display: inline-flex;
    width: var(--icon-size);
    height: var(--icon-size);
    color: var(--login-text-muted);
    transform: translateY(-50%);
    pointer-events: none;

    svg {
      width: 100%;
      height: 100%;
    }
  }

  &__search-input {
    .input__text {
      padding-left: calc(var(--icon-size) + var(--space-12) + var(--space-8));
    }
  }

  &__errors-toggle {
    flex-shrink: 0;
  }

  &__stream-error {
    @include mixins.notice(error);

    gap: var(--space-12);
  }

  &__stream-error-text {
    margin: 0;
  }

  &__stream-error-action {
    margin-left: auto;
    flex-shrink: 0;
  }

  &__log {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    background: var(--surface-subtle);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card);
  }

  &__scroll {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-8) 0;
    font-family: var(--font-mono);
    font-size: var(--text-mono);
    line-height: 22px;
    letter-spacing: normal;
    scrollbar-width: none;

    &::-webkit-scrollbar {
      display: none;
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: calc(var(--focus-ring-offset) * -1);
    }
  }

  &__viewport {
    position: relative;
    width: 100%;
  }

  &__line {
    position: absolute;
    top: 0;
    left: 0;
    display: flex;
    align-items: flex-start;
    width: 100%;
    min-height: 22px;
    padding: 0 var(--space-16);
    text-align: left;

    &--error {
      background: var(--error-bg);
    }
  }

  &__time {
    flex: 0 0 92px;
    width: 92px;
    color: var(--login-text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  &__level {
    flex: 0 0 56px;
    width: 56px;
    color: var(--login-text-secondary);
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }

  &__level--warn {
    color: var(--accent-text);
  }

  &__text {
    flex: 1 1 auto;
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--login-text-secondary);
  }

  &__line--error &__text,
  &__line--error &__level {
    color: var(--error);
  }

  &__empty {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
    min-height: 0;
    padding: var(--space-16);
    text-align: center;
  }

  &__empty-title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-heading-xs);
    line-height: var(--leading-heading-xs);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__empty-text {
    margin: 0;
    max-width: var(--settings-row-width);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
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
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  @include breakpoints.media-under-sm {
    &__toolbar {
      gap: var(--space-8);
    }

    &__sessions {
      width: 100%;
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
