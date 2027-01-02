<script setup lang="ts">
import { computed } from 'vue'
import { Icon, SegmentedControl, type SegmentedOption } from '@/06-shared'
import { useThemeSettings } from '@/04-features'
import type { ThemeMode } from '@/05-entities'

const props = withDefaults(defineProps<{
  variant?: 'icons' | 'labels'
}>(), {
  variant: 'labels',
})

const { currentMode, isSwitchDisabled, selectMode } = useThemeSettings()

const MODES: { value: ThemeMode; label: string; hint: string }[] = [
  { value: 'dark', label: 'Тёмная', hint: 'Тёмная тема' },
  { value: 'light', label: 'Светлая', hint: 'Светлая тема' },
]

const MODE_ICONS: Record<ThemeMode, 'moon' | 'sun'> = { dark: 'moon', light: 'sun' }

const modes = computed<SegmentedOption<ThemeMode>[]>(() =>
  MODES.map((mode): SegmentedOption<ThemeMode> => {
    if (props.variant === 'labels') return { value: mode.value, label: mode.label }
    return { value: mode.value, label: mode.label, tooltip: mode.hint, ariaLabel: mode.hint }
  }),
)

const controlVariant = computed((): 'plain' | 'compact' =>
  props.variant === 'icons' ? 'plain' : 'compact')
</script>

<template>
  <SegmentedControl
    class="theme-mode-toggle"
    aria-label="Режим темы"
    :variant="controlVariant"
    :options="modes"
    :model-value="currentMode"
    :disabled="isSwitchDisabled"
    @update:model-value="selectMode"
  >
    <template #default="{ option }">
      <Icon
        v-if="props.variant === 'icons'"
        class="theme-mode-toggle__icon"
        :type="MODE_ICONS[option.value]"
      />
      <template v-else>{{ option.label }}</template>
    </template>
  </SegmentedControl>
</template>

<style lang="scss">
.theme-mode-toggle {
  flex-shrink: 0;

  &__icon.icon {
    width: var(--icon-size-md);
    height: var(--icon-size-md);
  }
}
</style>
