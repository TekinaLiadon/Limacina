import { computed, onMounted, ref, type ComputedRef, type Ref } from 'vue'
import { useCoreStore, useNotificationStore } from '@/05-entities'
import { applyUpdateCmd, getErrorMessage, getLauncherVersions } from '@/06-shared/api'
import {
  reportError,
  runScopedAction,
  useAsyncRaceGuard,
  type UpdateInfo,
} from '@/06-shared'

const isVersionNewer = (target: string, current: string): boolean => {
  const targetParts = target.split(/[+-]/)
  const currentParts = current.split(/[+-]/)
  const targetBase = (targetParts[0] ?? '').split('.').map((part) => Number(part) || 0)
  const currentBase = (currentParts[0] ?? '').split('.').map((part) => Number(part) || 0)
  const length = Math.max(targetBase.length, currentBase.length)
  for (let i = 0; i < length; i += 1) {
    const diff = (targetBase[i] ?? 0) - (currentBase[i] ?? 0)
    if (diff !== 0) return diff > 0
  }
  const targetIsRelease = targetParts.length === 1
  const currentIsRelease = currentParts.length === 1
  if (targetIsRelease !== currentIsRelease) return targetIsRelease
  return false
}

export function useLauncherUpdate(): {
  versions: Ref<UpdateInfo[]>
  selectedVersion: Ref<string>
  currentVersion: ComputedRef<string>
  isLoading: Ref<boolean>
  loadError: Ref<string>
  isApplying: Ref<boolean>
  isApplyDisabled: ComputedRef<boolean>
  selectVersion: (version: string) => void
  handleApplyVersion: () => Promise<void>
  retryLoad: () => Promise<void>
} {
  const coreStore = useCoreStore()
  const notification = useNotificationStore()

  const versions = ref<UpdateInfo[]>([])
  const selectedVersion = ref<string>('')
  const isLoading = ref<boolean>(false)
  const loadError = ref<string>('')
  const isApplying = ref<boolean>(false)

  const currentVersion = computed((): string => coreStore.version)

  const isApplyDisabled = computed((): boolean => {
    return (
      isLoading.value ||
      isApplying.value ||
      versions.value.length === 0 ||
      !selectedVersion.value ||
      selectedVersion.value === currentVersion.value
    )
  })

  const loadGuard = useAsyncRaceGuard()

  const loadVersions = async (): Promise<void> => {
    await runScopedAction({
      guard: loadGuard,
      busyFlag: isLoading,
      errorTarget: loadError,
      errorMessage: 'Не удалось загрузить список версий лаунчера',
      run: getLauncherVersions,
      apply: (list: UpdateInfo[]): void => {
        versions.value = list
        if (!selectedVersion.value) selectedVersion.value = currentVersion.value
      },
    })
  }

  onMounted((): void => {
    void loadVersions()
  })

  const selectVersion = (version: string): void => {
    selectedVersion.value = version
  }

  const handleApplyVersion = async (): Promise<void> => {
    const target = selectedVersion.value
    if (!target || target === currentVersion.value || isApplying.value || versions.value.length === 0) return

    const action = isVersionNewer(target, currentVersion.value) ? 'Обновить' : 'Откатить'
    const confirmed = await notification.confirm(
      `${action} лаунчер на версию v${target}? Лаунчер перезапустится.`
    )
    if (!confirmed) return

    isApplying.value = true
    try {
      await applyUpdateCmd(target)
      notification.show(`Установлена версия v${target}, лаунчер перезапускается...`)
    } catch (e: unknown) {
      reportError('Не удалось применить версию лаунчера', e)
      notification.show(getErrorMessage(e))
    } finally {
      isApplying.value = false
    }
  }

  return {
    versions,
    selectedVersion,
    currentVersion,
    isLoading,
    loadError,
    isApplying,
    isApplyDisabled,
    selectVersion,
    handleApplyVersion,
    retryLoad: loadVersions,
  }
}
