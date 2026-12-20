import { onScopeDispose, ref, watch, type Ref } from 'vue'
import { useCoreStore, useNotificationStore, useSettingsStore, parseThemeId, resolveActiveTheme } from '@/05-entities'
import { saveTheme, setWindowBackgroundColor, cssDurationMs, reportError } from '@/06-shared'

const isSwitching = ref<boolean>(false)
const switchDirection = ref<'to-light' | 'to-dark'>('to-light')

function applyWindowBackground(theme: string): void {
  const probe = document.createElement('div')
  probe.setAttribute('data-theme', theme)
  document.documentElement.appendChild(probe)
  const color = getComputedStyle(probe).getPropertyValue('--html-bg').trim()
  probe.remove()
  if (!color) return
  setWindowBackgroundColor(color).catch((e: unknown): void => {
    reportError('Не удалось применить цвет окна', e)
  })
}

export function useThemeSwitchState(): {
  isSwitching: Ref<boolean>
  switchDirection: Ref<'to-light' | 'to-dark'>
} {
  return { isSwitching, switchDirection }
}

export function useTheme(): {
  isSwitching: Ref<boolean>
  switchDirection: Ref<'to-light' | 'to-dark'>
} {
  const settingsStore = useSettingsStore()
  const coreStore = useCoreStore()
  const notification = useNotificationStore()

  const applyTheme = (theme: string): void => {
    document.documentElement.setAttribute('data-theme', theme)
  }

  applyTheme(resolveActiveTheme(settingsStore.theme))
  applyWindowBackground(resolveActiveTheme(settingsStore.theme))

  let switchTimerId: ReturnType<typeof setTimeout> | null = null

  onScopeDispose((): void => {
    if (switchTimerId !== null) {
      clearTimeout(switchTimerId)
      switchTimerId = null
    }
    isSwitching.value = false
  })

  watch(() => settingsStore.theme, (newTheme: string, oldTheme: string | undefined): void => {
    if (switchTimerId !== null) {
      clearTimeout(switchTimerId)
      switchTimerId = null
    }
    if (settingsStore.lastHydratedTheme !== null) {
      const hydratedTheme = settingsStore.lastHydratedTheme
      settingsStore.clearHydratedTheme()
      if (newTheme === hydratedTheme) {
        applyTheme(resolveActiveTheme(newTheme))
        applyWindowBackground(resolveActiveTheme(newTheme))
        return
      }
    }
    if (!oldTheme || newTheme === oldTheme) return

    saveTheme(newTheme)
      .then((): void => {
        if (settingsStore.theme !== newTheme) return
        coreStore.patchLauncherConfig({ theme: newTheme })
      })
      .catch((e: unknown) => {
        reportError('Ошибка сохранения темы', e)
        notification.show('Тема применена, но не сохранена: после перезапуска вернётся прежняя')
      })

    const newMode = parseThemeId(newTheme).mode
    const oldMode = parseThemeId(oldTheme).mode
    const modeChanged: boolean = newMode !== oldMode

    if (!modeChanged || !settingsStore.animationsEnabled) {
      isSwitching.value = false
      applyTheme(resolveActiveTheme(newTheme))
      applyWindowBackground(resolveActiveTheme(newTheme))
      return
    }

    switchDirection.value = newMode === 'light' ? 'to-light' : 'to-dark'
    isSwitching.value = true
    applyWindowBackground(resolveActiveTheme(newTheme))

    switchTimerId = setTimeout(() => {
      applyTheme(resolveActiveTheme(newTheme))
      isSwitching.value = false
      switchTimerId = null
    }, cssDurationMs('--switch-duration', 1500))
  })

  return { isSwitching, switchDirection }
}
