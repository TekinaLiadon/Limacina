<script setup lang="ts">
import { computed } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { SegmentedControl, type SegmentedOption } from '@/06-shared'
import { useSettingsNav } from '@/04-features'

const router = useRouter()
const route = useRoute()

const { items: tabs } = useSettingsNav()

const settingsTabPanelId = 'settings-tabpanel'

const tabId = (key: string): string => `settings-tab-${key}`

const activeTabKey = computed<string | null>(() => {
  const active = tabs.value.find((tab) => tab.routeName === route.name)
  return active?.key ?? null
})

const options = computed<SegmentedOption<string>[]>(() =>
  tabs.value.map((tab) => ({
    value: tab.key,
    label: tab.label,
    disabled: !tab.isAvailable,
    tooltip: tab.isAvailable ? undefined : tab.reason,
  })),
)

const openTab = (key: string): void => {
  const tab = tabs.value.find((candidate) => candidate.key === key)
  if (tab?.isAvailable) router.push({ name: tab.routeName })
}
</script>

<template>
  <div class="settings-tabs">
    <SegmentedControl
      class="settings-tabs__list"
      semantics="tabs"
      activation="manual"
      aria-label="Настройки"
      :panel-id="settingsTabPanelId"
      id-prefix="settings-tab"
      :options="options"
      :model-value="activeTabKey ?? ''"
      stretch
      @update:model-value="openTab"
    />

    <div
      :id="settingsTabPanelId"
      class="settings-tabs__panel"
      role="tabpanel"
      :aria-labelledby="activeTabKey !== null ? tabId(activeTabKey) : undefined"
    >
      <slot />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.settings-tabs {
  .settings-tabs__list {
    display: none;
    margin-bottom: var(--tabs-gap);
  }

  &__panel {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  @include breakpoints.media-under-lg {
    .settings-tabs__list {
      display: flex;
      gap: var(--space-4);
    }

    .segmented__item {
      padding: var(--space-4) var(--space-8);
      font-size: var(--text-caption);
    }
  }

  @include breakpoints.media-under-sm {
    .settings-tabs__list {
      padding: var(--space-4);
    }
  }
}
</style>
