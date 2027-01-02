<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch, type ComponentPublicInstance } from 'vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { parseLogLine, type LogLineParts } from '@/04-features'
import type { ConsoleLog } from '@/06-shared'
import EmptyState from '@/03-widgets/common/EmptyState.vue'

interface DebugRow {
  parts: LogLineParts
  isError: boolean
}

interface EmptyStateText {
  title: string
  description: string
}

const props = defineProps<{
  logs: ConsoleLog[]
  activeLogs: ConsoleLog[]
  filteredLogs: ConsoleLog[]
  activeSession: string | null
}>()

const BOTTOM_THRESHOLD = 40

const rows = computed((): DebugRow[] => props.filteredLogs.map((log): DebugRow => {
  const parts: LogLineParts = parseLogLine(log.line)
  return { parts, isError: log.isError || parts.level === 'ERROR' }
}))

const rowAt = (index: number): DebugRow | undefined => rows.value[index]

const emptyStateText = computed((): EmptyStateText => {
  if (props.filteredLogs.length > 0) return { title: '', description: '' }
  if (props.logs.length === 0) {
    return {
      title: 'Логов пока нет',
      description: 'Строки появятся, когда лаунчер или игра что-нибудь запишут',
    }
  }
  if (props.activeLogs.length === 0) {
    return props.activeSession === null
      ? { title: 'Логов пока нет', description: 'Строки появятся, когда лаунчер или игра что-нибудь запишут' }
      : { title: 'В этой сессии пока нет логов', description: '' }
  }
  return { title: 'Под фильтр ничего не подошло', description: '' }
})

const parentRef = ref<HTMLDivElement | null>(null)
const isAutoScroll = ref<boolean>(true)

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

watch(() => props.filteredLogs.length, async (): Promise<void> => {
  if (!isAutoScroll.value) return
  await nextTick()
  scrollToBottom()
})

defineExpose({ isAutoScroll, enableAutoScroll })
</script>

<template>
  <div class="debug-log-list">
    <div
      v-if="props.filteredLogs.length > 0"
      ref="parentRef"
      class="debug-log-list__scroll"
      role="log"
      tabindex="0"
      @scroll.passive="onScroll"
    >
      <div
        class="debug-log-list__viewport"
        :style="{ height: `${virtualizer.getTotalSize()}px` }"
      >
        <div
          v-for="row in virtualizer.getVirtualItems()"
          :key="row.index"
          :data-index="row.index"
          :ref="measureRow"
          :style="{ transform: `translateY(${row.start}px)` }"
          class="debug-log-list__line"
          :class="{ 'debug-log-list__line--error': rowAt(row.index)?.isError ?? false }"
        >
          <span v-if="rowAt(row.index)?.parts.time" class="debug-log-list__time">{{ rowAt(row.index)?.parts.time }}</span>
          <span
            v-if="rowAt(row.index)?.parts.level"
            class="debug-log-list__level"
            :class="{ 'debug-log-list__level--warn': rowAt(row.index)?.parts.level === 'WARN' }"
          >{{ rowAt(row.index)?.parts.level }}</span>
          <span class="debug-log-list__text">{{ rowAt(row.index)?.parts.text }}</span>
        </div>
      </div>
    </div>
    <div v-else class="debug-log-list__empty">
      <EmptyState :title="emptyStateText.title" :text="emptyStateText.description" />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.debug-log-list {
  --log-line-height: 22px;
  --log-time-width: 92px;
  --log-level-width: 56px;

  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  background: var(--surface-subtle);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-card);

  &__scroll {
    @include mixins.scroll-area;
    @include mixins.text(mono, secondary);

    flex: 1 1 auto;
    padding: var(--space-8) 0;
    line-height: var(--log-line-height);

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
    min-height: var(--log-line-height);
    padding: 0 var(--space-16);
    text-align: left;

    &--error {
      background: var(--error-bg);
    }
  }

  &__time {
    @include mixins.text(mono, muted);
    @include mixins.truncate;

    flex: 0 0 var(--log-time-width);
    width: var(--log-time-width);
    line-height: inherit;
    font-variant-numeric: tabular-nums;
  }

  &__level {
    @include mixins.text(mono, secondary);
    @include mixins.truncate;

    flex: 0 0 var(--log-level-width);
    width: var(--log-level-width);
    line-height: inherit;
    font-weight: var(--weight-medium);
  }

  &__level--warn {
    color: var(--accent-text);
  }

  &__text {
    @include mixins.text(mono, secondary);

    flex: 1 1 auto;
    min-width: 0;
    line-height: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  &__line--error &__text,
  &__line--error &__level {
    color: var(--error);
  }

  &__empty {
    display: flex;
    flex: 1 1 auto;
    align-items: center;
    justify-content: center;
    min-height: 0;
  }
}
</style>
