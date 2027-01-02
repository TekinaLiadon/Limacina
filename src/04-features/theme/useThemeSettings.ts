import { storeToRefs } from 'pinia'
import type { ComputedRef, Ref } from 'vue'
import { useSettingsStore, THEME_FAMILIES, type ThemeFamily, type ThemeMode, type ThemePreview } from '@/05-entities'
import { useThemeSwitchState } from './useTheme'

export function useThemeSettings(): {
  families: ThemeFamily[]
  currentFamily: ComputedRef<string>
  currentMode: ComputedRef<ThemeMode>
  isSwitchDisabled: Ref<boolean>
  previewOf: (family: ThemeFamily) => ThemePreview
  selectFamily: (familyId: string) => void
  selectMode: (mode: ThemeMode) => void
} {
  const settingsStore = useSettingsStore()
  const { isSwitching } = useThemeSwitchState()
  const { themeFamily: currentFamily, themeMode: currentMode } = storeToRefs(settingsStore)

  const previewOf = (family: ThemeFamily): ThemePreview => family.preview[currentMode.value]

  const selectFamily = (familyId: string): void => {
    if (familyId === currentFamily.value) return
    settingsStore.setTheme(familyId, currentMode.value)
  }

  const selectMode = (mode: ThemeMode): void => {
    if (mode === currentMode.value) return
    settingsStore.setTheme(currentFamily.value, mode)
  }

  return {
    families: THEME_FAMILIES,
    currentFamily,
    currentMode,
    isSwitchDisabled: isSwitching,
    previewOf,
    selectFamily,
    selectMode,
  }
}
