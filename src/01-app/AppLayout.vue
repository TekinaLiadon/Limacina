<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useAccountsStore, useCoreStore, useModrinthUpdatesStore, useServerStore } from '@/05-entities'
import { useEscape } from '@/06-shared'
import { resolveNavigation, useAccountsPage, useProjectSwitch, provideShellMenus, useSettingsNav, type NavigationInput, type NavigationItem, type NavigationState } from '@/04-features'
import { AccountMenu, BottomBar, NoProjectsState, ProjectMenu, ServerUnavailableBanner, Spine, Titlebar } from '@/03-widgets'

const props = defineProps<{
  showDebug?: boolean
}>()

type ActiveNavigationItem = NavigationItem & { active: boolean }

const APPEARANCE_ROUTES: string[] = ['SettingsSkin', 'SettingsModel']
const SETTINGS_TAB_KEY = 'settings'
const SETTINGS_ROUTE_PREFIX = 'Settings'
const UNDER_LG_QUERY = '(max-width: 991px)'
const SPINE_PROJECT_SELECTOR = '.spine__project-tile, .spine__project-key'
const MENU_ANCHOR_SELECTOR = '.titlebar__project-pill, .titlebar__account-pill, .spine__project-tile, .spine__project-key, .spine__account, .home-toolbar__switch'
const MENU_WIDTH = 216
const MENU_MARGIN = 16

const router = useRouter()
const route = useRoute()
const coreStore = useCoreStore()
const accountsStore = useAccountsStore()
const serverStore = useServerStore()
const modrinthUpdatesStore = useModrinthUpdatesStore()
const { items: settingsNavItems } = useSettingsNav()
const { selectProject } = useProjectSwitch()
const { logins, handleSelect, handleDeleteAccount, showLoginForm, loadAccounts } = useAccountsPage({ withReadiness: false, autoInit: false })

const width = ref<number>(window.innerWidth)
const height = ref<number>(window.innerHeight)
const accountMenuOpen = ref<boolean>(false)
const projectMenuOpen = ref<boolean>(false)
const settingsMenuOpen = ref<boolean>(false)
const accountAnchor = ref<DOMRect | null>(null)
const projectAnchor = ref<DOMRect | null>(null)
const accountMenuDirection = ref<NavigationState['menuDirection'] | null>(null)
const projectMenuDirection = ref<NavigationState['menuDirection'] | null>(null)
const menusRef = ref<HTMLElement | null>(null)
const accountMenuRef = ref<{ focus?: () => void } | null>(null)
const projectMenuRef = ref<{ focus?: () => void } | null>(null)

let underLgQuery: MediaQueryList | null = null
let menuAnchor: HTMLElement | null = null

const debugMode = computed((): boolean => props.showDebug === true || (coreStore.launcherConfig?.debugMode ?? false))

const navigationInput = computed((): NavigationInput => ({
  viewport: { width: width.value, height: height.value },
  routeName: route.name as string,
  debugMode: debugMode.value,
  settings: settingsNavItems.value,
  modsUpdatesCount: modrinthUpdatesStore.updateCount,
}))

const navigation = computed((): NavigationState => resolveNavigation(navigationInput.value))

const projectVersion = computed((): string => coreStore.projectConfig?.mcVersion ?? '')

const isSettingsRoute = computed((): boolean => (route.name as string).startsWith(SETTINGS_ROUTE_PREFIX))

const showShellServerBanner = computed((): boolean => route.name !== 'Accounts')

const routeIsActive = (routeName: string): boolean => {
  if (routeName === '') return false
  const current = route.name as string
  if (routeName === 'SettingsSkin') return APPEARANCE_ROUTES.includes(current)
  return routeName === current
}

const itemActive = (item: NavigationItem): boolean =>
  item.key === SETTINGS_TAB_KEY ? isSettingsRoute.value : routeIsActive(item.routeName)

const spineItems = computed((): ActiveNavigationItem[] =>
  navigation.value.navItems.map((item) => ({ ...item, active: routeIsActive(item.routeName) })))

const bottomTabs = computed((): ActiveNavigationItem[] =>
  navigation.value.bottomTabs.map((item) => ({ ...item, active: itemActive(item) })))

const settingsItems = computed((): ActiveNavigationItem[] =>
  navigation.value.settingsItems.map((item) => ({ ...item, active: routeIsActive(item.routeName) })))

const projectDisplay = computed((): 'tile' | 'key' => (navigation.value.showProjectTile ? 'tile' : 'key'))

const menuDirection = computed((): NavigationState['menuDirection'] => navigation.value.menuDirection)

const accountDirection = computed((): NavigationState['menuDirection'] =>
  accountMenuDirection.value ?? menuDirection.value,
)

const projectDirection = computed((): NavigationState['menuDirection'] =>
  projectMenuDirection.value ?? menuDirection.value,
)

const syncViewport = (): void => {
  width.value = window.innerWidth
  height.value = window.innerHeight
}

const clampMenuOffset = (offset: number): number =>
  Math.min(Math.max(offset, 0), Math.max(0, window.innerWidth - MENU_WIDTH - MENU_MARGIN))

const menuStyle = (
  rect: DOMRect | null,
  direction: NavigationState['menuDirection'],
  anchor: 'left' | 'right',
): Record<string, string> => {
  if (direction === 'down') {
    if (rect === null) {
      return anchor === 'right'
        ? { top: 'calc(var(--titlebar-height) + var(--space-8))', right: 'var(--space-16)' }
        : { top: 'calc(var(--titlebar-height) + var(--space-8))', left: 'var(--space-16)' }
    }
    if (anchor === 'right') {
      return {
        top: `calc(${rect.bottom}px + var(--space-8))`,
        right: `${clampMenuOffset(window.innerWidth - rect.right)}px`,
      }
    }
    return {
      top: `calc(${rect.bottom}px + var(--space-8))`,
      left: `${clampMenuOffset(rect.left - 10)}px`,
    }
  }
  return {
    bottom: rect === null ? 'calc(var(--space-16) + var(--nav-row-height))' : `calc(${window.innerHeight - rect.top}px + var(--space-16))`,
    left: rect === null ? 'var(--space-12)' : `${clampMenuOffset(rect.left)}px`,
  }
}

const anchorRect = (selector: string): DOMRect | null => {
  const element = document.querySelector(selector)
  return element instanceof HTMLElement ? element.getBoundingClientRect() : null
}

const rememberAnchor = (): void => {
  menuAnchor = document.activeElement instanceof HTMLElement ? document.activeElement : null
}

const closeMenus = (): void => {
  accountMenuOpen.value = false
  projectMenuOpen.value = false
}

const focusOpenMenu = async (): Promise<void> => {
  await nextTick()
  if (accountMenuOpen.value) accountMenuRef.value?.focus?.()
  else if (projectMenuOpen.value) projectMenuRef.value?.focus?.()
}

const handleDocumentClick = (event: MouseEvent): void => {
  const { target } = event
  if (!(target instanceof Node)) return
  if (menusRef.value?.contains(target)) return
  if (target instanceof Element && target.closest(MENU_ANCHOR_SELECTOR) !== null) return
  closeMenus()
}

const handleMenusEscape = (): void => {
  closeMenus()
  menuAnchor?.focus()
  menuAnchor = null
}

const toggleAccountMenu = (
  rect: DOMRect,
  direction?: NavigationState['menuDirection'],
): void => {
  if (accountMenuOpen.value) {
    accountMenuOpen.value = false
    return
  }
  rememberAnchor()
  projectMenuOpen.value = false
  accountAnchor.value = rect
  accountMenuDirection.value = direction ?? null
  accountMenuOpen.value = true
  void focusOpenMenu()
  void loadAccounts()
}

const toggleProjectMenu = (
  rect: DOMRect | null = null,
  direction?: NavigationState['menuDirection'],
): void => {
  if (!coreStore.hasProjects) return
  if (projectMenuOpen.value) {
    projectMenuOpen.value = false
    return
  }
  rememberAnchor()
  accountMenuOpen.value = false
  projectAnchor.value = rect ?? anchorRect(SPINE_PROJECT_SELECTOR)
  projectMenuDirection.value = direction ?? null
  projectMenuOpen.value = true
  void focusOpenMenu()
}

const selectRoute = (routeName: string): void => {
  void router.push({ name: routeName })
}

const selectBottomTab = (key: string): void => {
  settingsMenuOpen.value = false
  const tab = navigation.value.bottomTabs.find((item) => item.key === key)
  if (tab !== undefined) selectRoute(tab.routeName)
}

const selectSettingsSection = (routeName: string): void => {
  settingsMenuOpen.value = false
  selectRoute(routeName)
}

const selectAccount = (account: string): void => {
  closeMenus()
  handleSelect(account)
}

const deleteAccountEntry = (account: string): void => {
  closeMenus()
  void handleDeleteAccount(account)
}

const enterNewAccount = (): void => {
  closeMenus()
  void router.push({ name: 'Accounts' })
  showLoginForm()
}

const chooseProject = (project: string): void => {
  closeMenus()
  void selectProject(project)
}

const openAddProfile = (): void => {
  void router.push({ name: 'AddProfile' })
}

provideShellMenus({
  openAccountMenu: (rect: DOMRect): void => toggleAccountMenu(rect, 'down'),
  openProjectMenu: (rect: DOMRect): void => toggleProjectMenu(rect, 'down'),
})

useEscape((): boolean => accountMenuOpen.value || projectMenuOpen.value, handleMenusEscape)

watch(
  (): boolean => accountMenuOpen.value || projectMenuOpen.value,
  (open: boolean): void => {
    if (open) {
      document.addEventListener('click', handleDocumentClick)
      return
    }
    document.removeEventListener('click', handleDocumentClick)
  },
)

onMounted((): void => {
  underLgQuery = window.matchMedia(UNDER_LG_QUERY)
  underLgQuery.addEventListener('change', syncViewport)
  window.addEventListener('resize', syncViewport)
})

onBeforeUnmount((): void => {
  underLgQuery?.removeEventListener('change', syncViewport)
  underLgQuery = null
  window.removeEventListener('resize', syncViewport)
  document.removeEventListener('click', handleDocumentClick)
})
</script>

<template>
  <div class="app-layout">
    <Titlebar
      :view="navigation.view"
      :labels="navigation.showLabels"
      @open-project="toggleProjectMenu"
      @open-account="toggleAccountMenu"
    />

    <div class="app-layout__body">
      <Spine
        v-if="navigation.view === 'spine'"
        :items="spineItems"
        :project="coreStore.currentProject"
        :project-version="projectVersion"
        :account-name="accountsStore.currentUsername"
        :project-display="projectDisplay"
        @select="selectRoute"
        @open-account="toggleAccountMenu"
        @open-project="toggleProjectMenu()"
      />

      <div class="app-layout__sheet">
        <ServerUnavailableBanner v-if="showShellServerBanner" />
        <NoProjectsState v-if="!coreStore.hasProjects" @add-profile="openAddProfile" />
        <router-view v-else v-slot="{ Component }">
          <Transition name="page" mode="out-in">
            <component :is="Component" />
          </Transition>
        </router-view>
      </div>
    </div>

    <BottomBar
      v-if="navigation.view === 'bottom'"
      :items="bottomTabs"
      :settings-items="settingsItems"
      :labels="navigation.showLabels"
      :menu-open="settingsMenuOpen"
      @select="selectBottomTab"
      @select-settings="selectSettingsSection"
      @toggle-menu="settingsMenuOpen = $event"
    />

    <div ref="menusRef" class="app-layout__menus">
      <AccountMenu
        v-show="accountMenuOpen"
        ref="accountMenuRef"
        class="app-layout__menu"
        :accounts="logins"
        :selected="accountsStore.currentUsername"
        :direction="accountDirection"
        :style="menuStyle(accountAnchor, accountDirection, 'right')"
        @open-account="selectAccount"
        @delete-account="deleteAccountEntry"
        @enter-new="enterNewAccount"
      />
      <ProjectMenu
        v-if="projectMenuOpen"
        ref="projectMenuRef"
        class="app-layout__menu"
        :projects="coreStore.projects"
        :current="coreStore.currentProject"
        :direction="projectDirection"
        :server-online="serverStore.isServerReachable === true"
        :offline-profile="coreStore.isOfflineProject"
        :style="menuStyle(projectAnchor, projectDirection, 'left')"
        @select-project="chooseProject"
      />
    </div>
  </div>
</template>

<style lang="scss">
.app-layout {
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100vh;
  background: var(--login-bg-form);
  overflow: hidden;

  &__body {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  &__sheet {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    overflow-y: auto;
  }

  &__menus {
    display: contents;
  }

  &__menu {
    position: fixed;
    z-index: var(--z-dropdown);
  }
}

:root {
  --notification-offset-top: calc(var(--titlebar-height) + var(--space-16));
  --notification-offset-right: var(--space-16);
}
</style>
