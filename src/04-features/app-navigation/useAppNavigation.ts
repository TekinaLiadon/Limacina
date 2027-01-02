import { watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useCoreStore } from '@/05-entities'
import { startOfflineSetupRedirect } from '@/04-features/setup/useOfflineSetup'

export function useAppNavigation(): void {
  const router = useRouter()
  const route = useRoute()
  const coreStore = useCoreStore()

  startOfflineSetupRedirect()

  watch((): boolean => coreStore.launcherConfig?.debugMode ?? false, (visible: boolean): void => {
    if (!visible && route.name === 'Debug') {
      void router.push({ name: 'Accounts' })
    }
  }, { immediate: true })
}
