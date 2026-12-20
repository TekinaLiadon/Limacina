<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useAccountsPage, useProjectSwitch, useServerStatus, useShellMenus } from '@/04-features'
import { useAccountsStore, useCoreStore, useLaunchStore, useServerStore, LOADER_LABELS } from '@/05-entities'
import { Preloader } from '@/06-shared'
import { LaunchScene, NoProjectsState } from '@/03-widgets'

const router = useRouter()
const coreStore = useCoreStore()
const accountsStore = useAccountsStore()
const launchStore = useLaunchStore()
const serverStore = useServerStore()
const { isSwitching } = useProjectSwitch()
const { refreshServerStatus, isRefreshing } = useServerStatus()
const shellMenus = useShellMenus()
const {
  isLoading,
  errorMessage,
  loginsError,
  loadAccounts,
  isLaunching,
  showAuth,
  activeSubTab,
  launchSteps,
  activeProgress,
  launchInterrupted,
  loginError,
  copyError,
  sceneUsername,
  isCancelPending,
  isServerOffline,
  sessionViewDismissed,
  dismissSessionView,
  handleLaunch,
  goToAccounts,
  showBack,
  readiness,
  characterSource,
  isCharacterLoading,
} = useAccountsPage({ withCharacter: true, withReadiness: true })

const SHEET_WIDE_MIN_WIDTH = 800

const pageRef = ref<HTMLElement | null>(null)
const pageWidth = ref<number>(window.innerWidth)
const isNarrowSheet = ref<boolean>(window.innerWidth < SHEET_WIDE_MIN_WIDTH)
let pageObserver: ResizeObserver | null = null

const observePageWidth = (): void => {
  const element = pageRef.value
  if (element === null || typeof ResizeObserver === 'undefined') return
  pageObserver = new ResizeObserver((entries: ResizeObserverEntry[]): void => {
    const [entry] = entries
    if (entry === undefined) return
    const borderSize = entry.borderBoxSize?.[0]?.inlineSize
    const sheetWidth = borderSize ?? element.clientWidth
    if (sheetWidth > 0) isNarrowSheet.value = sheetWidth < SHEET_WIDE_MIN_WIDTH
    pageWidth.value = entry.contentRect.width
  })
  pageObserver.observe(element)
}

onMounted(observePageWidth)

onBeforeUnmount(() => {
  pageObserver?.disconnect()
  pageObserver = null
})

const projectName = computed((): string => coreStore.currentProject)

const versionLine = computed((): string => {
  const config = coreStore.projectConfig
  if (config === null) return ''
  return `Minecraft ${config.mcVersion} с ${LOADER_LABELS[config.modLoader]}`
})

const isSingleProfile = computed((): boolean => coreStore.isOfflineProject)

const goToAddProfile = (): void => {
  void router.push({ name: 'AddProfile' })
}

const goToProjectSettings = (): void => {
  void router.push({ name: 'SettingsProject' })
}

const openAccountMenu = (rect: DOMRect): void => {
  shellMenus?.openAccountMenu(rect)
}

const openProjectMenu = (rect: DOMRect): void => {
  shellMenus?.openProjectMenu(rect)
}
</script>

<template>
  <div ref="pageRef" class="accounts-page" :class="{ 'accounts-page--narrow': isNarrowSheet }">
    <Preloader v-if="isSwitching" text="Смена проекта..." />
    <NoProjectsState
      v-else-if="!coreStore.hasProjects"
      @add-profile="goToAddProfile"
    />
    <LaunchScene
      v-else
      v-model:active-tab="activeSubTab"
      :username="sceneUsername"
      :has-session="accountsStore.isLoggedIn"
      :is-loading="isLoading"
      :is-launching="isLaunching"
      :is-cancel-pending="isCancelPending"
      :is-interrupted="launchInterrupted"
      :progress="activeProgress"
      :steps="launchSteps"
      :session-usernames="launchStore.gameUsernames"
      :session-view-dismissed="sessionViewDismissed"
      :server-offline="isServerOffline"
      :login-error="loginError"
      :select-error="errorMessage"
      :logins-error="loginsError"
      :show-auth="showAuth"
      :show-back="showBack"
      :project-name="projectName"
      :version-line="versionLine"
      :server-status="serverStore.serverStatus"
      :width="pageWidth"
      :nodes="readiness.nodes"
      :is-single-profile="isSingleProfile"
      :character-source="characterSource"
      :is-character-loading="isCharacterLoading"
      :is-refreshing="isRefreshing"
      @launch="handleLaunch"
      @retry-logins="loadAccounts"
      @refresh="refreshServerStatus"
      @add-profile="goToAddProfile"
      @readiness-action="goToProjectSettings"
      @cancel="goToAccounts"
      @auth-back="goToAccounts"
      @copy-error="copyError"
      @back-to-accounts="dismissSessionView"
      @open-project="openProjectMenu"
      @open-account="openAccountMenu"
    />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.accounts-page {
  @include mixins.page-scaffold(none);

  gap: var(--space-16);
  overflow: hidden auto;

  &--narrow {
    padding: var(--space-16);
  }
}
</style>
