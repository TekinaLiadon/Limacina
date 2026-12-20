import { computed, type ComputedRef } from 'vue'
import { useCoreStore, useAccountsStore } from '@/05-entities'
import { authLogins, getErrorMessage } from '@/06-shared/api'
import { captureProjectScope, reportError } from '@/06-shared'

export function useAccountsList(): {
  logins: ComputedRef<string[]>
  loadAccounts: () => Promise<void>
} {
  const coreStore = useCoreStore()
  const store = useAccountsStore()

  const logins = computed((): string[] => store.logins)

  const loadAccounts = async (): Promise<void> => {
    const scope = captureProjectScope((): string => coreStore.currentProject)
    if (!scope.project) return

    store.isLoginsLoading = true
    store.loginsError = ''
    try {
      const loadedLogins = await authLogins(scope.project)
      if (!scope.isCurrent()) return
      store.setLogins(scope.project, loadedLogins)
    } catch (e: unknown) {
      if (!scope.isCurrent()) return
      store.loginsError = getErrorMessage(e)
      reportError('Не удалось загрузить аккаунты', e)
    } finally {
      if (scope.isCurrent()) {
        store.isLoginsLoading = false
      }
    }
  }

  return {
    logins,
    loadAccounts,
  }
}
