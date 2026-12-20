<script setup lang="ts">
import { SegmentedControl, type SegmentedOption } from '@/06-shared'
import type { ModsView } from '@/03-widgets/types'

const props = defineProps<{
  activeView: ModsView
  installedCount: number
  updatesCount: number
}>()

const emit = defineEmits<{
  'update:activeView': [view: ModsView]
}>()

const viewTabs: SegmentedOption<ModsView>[] = [
  { value: 'catalog', label: 'Каталог' },
  { value: 'installed', label: 'Установленные' },
]
</script>

<template>
  <SegmentedControl
    class="modrinth-views"
    semantics="tabs"
    aria-label="Режим модов"
    panel-id="modrinth-view-panel"
    id-prefix="modrinth-view"
    :options="viewTabs"
    :model-value="props.activeView"
    @update:model-value="emit('update:activeView', $event)"
  >
    <template #default="{ option }">
      {{ option.label }}
      <template v-if="option.value === 'installed'">
        <span class="segmented__count">{{ props.installedCount }}</span>
        <span v-if="props.updatesCount > 0" class="segmented__count segmented__count--accent">
          {{ props.updatesCount }}
        </span>
      </template>
    </template>
  </SegmentedControl>
</template>

<style lang="scss">
.modrinth-views {
  align-self: flex-start;
}
</style>
