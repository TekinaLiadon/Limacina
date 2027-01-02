import { computed, onMounted, onScopeDispose, ref, watch, type ComputedRef, type Ref } from 'vue'
import { useAccountsStore, useCoreStore } from '@/05-entities'
import { authLogins, authRefresh, getErrorMessage, getSessionInfo } from '@/06-shared/api'
import { captureProjectScope, reportError, useAsyncRaceGuard } from '@/06-shared'

interface AppearanceSession {
  isLoading: Ref<boolean>
  isAvailable: ComputedRef<boolean>
  errorMessage: Ref<string>
  retry: () => Promise<void>
}

export function useAppearanceSession(): AppearanceSession {
  const coreStore = useCoreStore()
  const accountsStore = useAccountsStore()
  const guard = useAsyncRaceGuard()
  const errorMessage = ref<string>('')
  const isLoading = ref<boolean>(!coreStore.isOfflineProject && !accountsStore.isLoggedIn)

  const isAvailable = computed((): boolean =>
    coreStore.isOfflineProject || accountsStore.isLoggedIn,
  )

  const restore = async (): Promise<void> => {
    const generation = guard.next()
    errorMessage.value = ''
    if (coreStore.isOfflineProject || accountsStore.isLoggedIn) {
      isLoading.value = false
      return
    }
    const scope = captureProjectScope((): string => coreStore.currentProject)
    if (!scope.project) {
      isLoading.value = false
      return
    }
    isLoading.value = true
    try {
      const existing = await getSessionInfo()
      if (!guard.isCurrent(generation) || !scope.isCurrent()) return
      if (existing !== null) {
        accountsStore.applySession(existing)
        return
      }
      if (accountsStore.logins.length === 0) {
        const logins = await authLogins(scope.project)
        if (!guard.isCurrent(generation) || !scope.isCurrent()) return
        accountsStore.setLogins(scope.project, logins)
      }
      const username = accountsStore.currentUsername
      if (username === '') return
      await authRefresh(scope.project, username)
      if (!guard.isCurrent(generation) || !scope.isCurrent()) return
      const session = await getSessionInfo()
      if (!guard.isCurrent(generation) || !scope.isCurrent()) return
      if (session !== null) accountsStore.applySession(session)
      else accountsStore.clearSessionState()
    } catch (e: unknown) {
      if (!guard.isCurrent(generation) || !scope.isCurrent()) return
      accountsStore.clearSessionState()
      errorMessage.value = getErrorMessage(e)
      reportError('Не удалось восстановить сессию аккаунта', e)
    } finally {
      if (guard.isCurrent(generation)) isLoading.value = false
    }
  }

  onMounted((): void => {
    if (isLoading.value) void restore()
  })

  watch(
    (): string => coreStore.currentProject,
    (): void => {
      void restore()
    },
  )

  onScopeDispose((): void => {
    guard.cancel()
  })

  return {
    isLoading,
    isAvailable,
    errorMessage,
    retry: restore,
  }
}
