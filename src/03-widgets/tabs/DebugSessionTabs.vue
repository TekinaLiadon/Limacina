<script setup lang="ts">
import { computed } from 'vue'
import { IconButton, useRovingTabs } from '@/06-shared'
import Pill from '@/03-widgets/common/Pill.vue'

interface SessionTab {
  name: string
  isLive: boolean
}

interface SessionTabOption {
  key: string
  label: string
  session: string | null
  isClosable: boolean
}

const props = defineProps<{
  tabs: SessionTab[]
  activeSession: string | null
}>()

const emit = defineEmits<{
  select: [session: string | null]
  close: [session: string]
}>()

const ALL_SESSION_KEY = 'all'
const SESSION_TAB_PREFIX = 'session:'

const sessionTabKey = (session: string | null): string => (session === null ? ALL_SESSION_KEY : `${SESSION_TAB_PREFIX}${session}`)

const sessionTabId = (key: string): string => `debug-session-tab-${encodeURIComponent(key)}`

const sessionTabItems = computed((): SessionTabOption[] => [
  { key: ALL_SESSION_KEY, label: 'Все', session: null, isClosable: false },
  ...props.tabs.map((session): SessionTabOption => ({
    key: sessionTabKey(session.name),
    label: session.name,
    session: session.name,
    isClosable: !session.isLive,
  })),
])

const isActive = (key: string): boolean => key === sessionTabKey(props.activeSession)

const selectTab = (tab: SessionTabOption): void => {
  emit('select', tab.session)
}

const closeTab = (tab: SessionTabOption): void => {
  if (tab.session === null) return
  emit('close', tab.session)
}

const { handleKeydown } = useRovingTabs<string>({
  tabs: (): SessionTabOption[] => sessionTabItems.value,
  isActive,
  tabId: sessionTabId,
  select: (key: string): void => {
    const item = sessionTabItems.value.find((tab) => tab.key === key)
    if (!item) return
    selectTab(item)
  },
})
</script>

<template>
  <div
    class="debug-session-tabs"
    role="tablist"
    aria-label="Потоки консоли"
    @keydown="handleKeydown"
  >
    <Pill
      v-for="tab in sessionTabItems"
      :key="tab.key"
      class="debug-session-tabs__chip"
      :label="tab.label"
      :active="isActive(tab.key)"
      :id="sessionTabId(tab.key)"
      role="tab"
      :aria-selected="isActive(tab.key)"
      :tabindex="isActive(tab.key) ? 0 : -1"
      @select="selectTab(tab)"
    >
      <template v-if="tab.isClosable" #trailing>
        <span class="debug-session-tabs__close-wrap" @click.stop>
          <IconButton
            class="debug-session-tabs__chip-close"
            :size="24"
            :label="`Закрыть лог сессии ${tab.label}`"
            tooltip=""
            @click="closeTab(tab)"
          >
            <svg viewBox="0 0 12 12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
              <path d="M3 3l6 6M9 3l-6 6" />
            </svg>
          </IconButton>
        </span>
      </template>
    </Pill>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';
@use '@/01-app/assets/mixins';

.debug-session-tabs {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;

  &__close-wrap {
    display: inline-flex;
    align-items: center;
  }

  &__chip-close.icon-button {
    border-radius: var(--radius-pill);
    color: inherit;

    &:hover:not(:disabled) {
      color: var(--error);
    }
  }

  @include breakpoints.media-under-sm {
    width: 100%;
  }
}
</style>
