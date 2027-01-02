import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { defineComponent, h, nextTick, ref, type VNode } from 'vue'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import AppLayout from '../AppLayout.vue'
import { useAccountsStore, useCoreStore, useModrinthUpdatesStore, useNotificationStore, useSettingsDirtyStore } from '@/05-entities'
import { createResponsiveMatchMedia } from '@/test-support/dom'
import { makeLauncherConfig, makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

interface SettingsSourceItem {
  key: string
  label: string
  routeName: string
  isAvailable: boolean
  reason: string
}

interface NavItemShape {
  key: string
  label: string
  routeName: string
  icon: string
  isAvailable: boolean
  reason: string
  nested: boolean
  kind: string
  badgeCount: number
  active?: boolean
}

interface TabShape {
  key: string
  label: string
  icon: string
  active?: boolean
  badgeCount: number
}

const currentRoute: { name: string } = { name: 'Accounts' }
const routerPush = vi.fn()

vi.mock('vue-router', () => ({
  useRouter: (): { push: (location: unknown) => void } => ({ push: routerPush }),
  useRoute: (): { name: string } => currentRoute,
}))

const deleteAccount = vi.hoisted(() => vi.fn())

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  deleteAccount,
}))

const settingsNavItems = ref<SettingsSourceItem[]>([
  { key: 'launcher', label: 'Лаунчер', routeName: 'SettingsLauncher', isAvailable: true, reason: '' },
  { key: 'project', label: 'Проект', routeName: 'SettingsProject', isAvailable: false, reason: 'Проект ещё не инициализирован' },
  { key: 'game', label: 'Игра', routeName: 'SettingsGame', isAvailable: true, reason: '' },
  { key: 'account', label: 'Аккаунт', routeName: 'SettingsAccount', isAvailable: false, reason: 'Требуется авторизация' },
  { key: 'skin', label: 'Скин', routeName: 'SettingsSkin', isAvailable: true, reason: '' },
  { key: 'model', label: 'Модель', routeName: 'SettingsModel', isAvailable: true, reason: '' },
])

const selectProject = vi.fn()
const isProjectSwitching = ref(false)
const canSwitch = ref(true)
const projectOptions = ref([{ title: 'Cordelia', value: 'Cordelia' }])

const logins = ref<string[]>([])
const selectedUsername = ref('')
const handleSelect = vi.fn()
const handleDeleteAccount = vi.fn()
const showLoginForm = vi.fn()
const loadAccounts = vi.fn()
const accountsOptions: (Record<string, unknown> | undefined)[] = []

const themeIsSwitching = ref(false)

vi.mock('@/04-features', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/04-features')>()
  const { ref: createRef } = await import('vue')
  return {
    ...actual,
    useSettingsNav: () => ({ items: settingsNavItems }),
    useProjectSwitch: () => ({ projectOptions, canSwitch, isSwitching: isProjectSwitching, selectProject }),
    useAccounts: (options?: Record<string, unknown>) => {
      accountsOptions.push(options)
      return { logins, selectedUsername, handleSelect, handleDeleteAccount, showLoginForm, loadAccounts }
    },
    useTheme: () => ({ isSwitching: themeIsSwitching, switchDirection: createRef('to-light') }),
  }
})

const RECT = {
  x: 12,
  y: 8,
  width: 100,
  height: 28,
  top: 8,
  right: 112,
  bottom: 36,
  left: 12,
  toJSON: (): Record<string, never> => ({}),
} as DOMRect

const TitlebarStub = defineComponent({
  name: 'Titlebar',
  props: { view: { type: String, default: '' }, labels: { type: Boolean, default: true } },
  emits: ['open-project', 'open-account'],
  setup: () => (): VNode => h('header', { class: 'titlebar-stub' }),
})

const SpineStub = defineComponent({
  name: 'Spine',
  props: {
    items: { type: Array, default: (): NavItemShape[] => [] },
    project: { type: String, default: '' },
    projectVersion: { type: String, default: '' },
    accountName: { type: String, default: '' },
    projectDisplay: { type: String, default: '' },
  },
  emits: ['select', 'open-account', 'open-project'],
  setup: () => (): VNode => h('nav', { class: 'spine-stub' }),
})

const BottomBarStub = defineComponent({
  name: 'BottomBar',
  props: {
    items: { type: Array, default: (): TabShape[] => [] },
    settingsItems: { type: Array, default: (): SettingsSourceItem[] => [] },
    labels: { type: Boolean, default: false },
    menuOpen: { type: Boolean, default: false },
  },
  emits: ['select', 'select-settings', 'toggle-menu'],
  setup: () => (): VNode => h('nav', { class: 'bottom-bar-stub' }),
})

const AccountMenuStub = defineComponent({
  name: 'AccountMenu',
  props: {
    accounts: { type: Array, default: (): string[] => [] },
    selected: { type: String, default: '' },
  },
  emits: ['open-account', 'delete-account', 'enter-new'],
  setup: () => (): VNode => h('div', { class: 'account-menu-stub' }),
})

const ProjectMenuStub = defineComponent({
  name: 'ProjectMenu',
  props: {
    projects: { type: Array, default: (): string[] => [] },
    current: { type: String, default: '' },
    serverOnline: { type: Boolean, default: false },
    offlineProfile: { type: Boolean, default: false },
  },
  emits: ['select-project'],
  setup: () => (): VNode => h('div', { class: 'project-menu-stub' }),
})

const responsiveMedia = createResponsiveMatchMedia()
const { setViewport } = responsiveMedia

let pinia: Pinia

const mountLayout = () =>
  mount(AppLayout, {
    attachTo: document.body,
    global: {
      plugins: [pinia],
      stubs: {
        Titlebar: TitlebarStub,
        Spine: SpineStub,
        BottomBar: BottomBarStub,
        AccountMenu: AccountMenuStub,
        ProjectMenu: ProjectMenuStub,
        ServerUnavailableBanner: true,
        'router-view': true,
      },
    },
  })

type LayoutWrapper = ReturnType<typeof mountLayout>

const titlebar = (wrapper: LayoutWrapper) => wrapper.findComponent(TitlebarStub)
const spine = (wrapper: LayoutWrapper) => wrapper.findComponent(SpineStub)
const bottomBar = (wrapper: LayoutWrapper) => wrapper.findComponent(BottomBarStub)
const accountMenu = (wrapper: LayoutWrapper) => wrapper.findComponent(AccountMenuStub)
const projectMenu = (wrapper: LayoutWrapper) => wrapper.findComponent(ProjectMenuStub)

const navViews = (wrapper: LayoutWrapper): number =>
  [spine(wrapper).exists(), bottomBar(wrapper).exists()].filter(Boolean).length

const requireView = <W extends { exists: () => boolean }>(view: W, message: string): W => {
  if (!view.exists()) throw new Error(message)
  return view
}

const spineItems = (wrapper: LayoutWrapper): NavItemShape[] => spine(wrapper).props('items') as NavItemShape[]
const bottomTabs = (wrapper: LayoutWrapper): TabShape[] => bottomBar(wrapper).props('items') as TabShape[]

const activeLabels = (wrapper: LayoutWrapper, view: 'spine' | 'bottom'): string[] => {
  const items: { label: string; active?: boolean }[] =
    view === 'spine' ? spineItems(wrapper) : bottomTabs(wrapper)
  return items.filter((item) => item.active === true).map((item) => item.label)
}

const modsSpineItem = (wrapper: LayoutWrapper) =>
  spineItems(wrapper).find((item) => item.label === 'Моды' || item.routeName === 'Mods')

const modsBottomTab = (wrapper: LayoutWrapper) =>
  bottomTabs(wrapper).find((tab) => tab.label === 'Моды' || tab.key === 'mods')

const layoutSource = (): string => readFileSync(join(process.cwd(), 'src/01-app/AppLayout.vue'), 'utf-8')

const styleSource = (source: string): string => source.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''

const rootDeclarations = (source: string): string =>
  [...source.matchAll(/:root\s*\{([^}]*)\}/g)].map((match) => match[1] ?? '').join('\n')

const ALL_PROJECTS: string[] = ['Cordelia', 'Sunhaven', 'Sandbox']
const ALL_LOGINS: string[] = ['Tekina', 'Notch', 'Liadon']

beforeEach((): void => {
  pinia = createPinia()
  setActivePinia(pinia)
  currentRoute.name = 'Accounts'
  window.innerWidth = 1440
  window.innerHeight = 900
  responsiveMedia.reset()
  vi.stubGlobal('matchMedia', responsiveMedia.matchMedia)

  const core = useCoreStore()
  setProjectScope(core, 'Cordelia', [...ALL_PROJECTS])
  core.version = '0.9.0'
  core.launcherConfig = makeLauncherConfig({
    launcherPath: '/home/user/Limacina',
    keepOldConfigs: false,
    systemNotifications: false,
    minimizeToTray: false,
    currentProject: null,
    debugMode: true,
    projectNames: [...ALL_PROJECTS],
  })
  const accounts = useAccountsStore()
  accounts.setLogins('Cordelia', [...ALL_LOGINS])
  accounts.selectedUsername = 'Tekina'
  accounts.session = { uuid: 'uuid-tekina', username: 'Tekina' }
  logins.value = [...ALL_LOGINS]
  selectedUsername.value = 'Tekina'
  isProjectSwitching.value = false
  themeIsSwitching.value = false
})

afterEach((): void => {
  document.body.innerHTML = ''
  vi.unstubAllGlobals()
  routerPush.mockClear()
  selectProject.mockClear()
  handleSelect.mockClear()
  handleDeleteAccount.mockClear()
  showLoginForm.mockClear()
  loadAccounts.mockClear()
  deleteAccount.mockClear()
  accountsOptions.length = 0
})

describe('shell composition (TC-30)', () => {
  it.each([
    'Accounts',
    'AddProfile',
    'Mods',
    'Debug',
    'SettingsLauncher',
    'SettingsProject',
    'SettingsGame',
    'SettingsSkin',
    'SettingsAccount',
    'SettingsModel',
  ])(
    'TC-30: keeps the titlebar and one navigation view on the %s route',
    (routeName) => {
      currentRoute.name = routeName
      const wrapper = mountLayout()

      expect(titlebar(wrapper).exists()).toBe(true)
      expect(navViews(wrapper)).toBe(1)
      expect(wrapper.find('router-view-stub').exists()).toBe(true)

      wrapper.unmount()
    },
  )

  it('TC-30: renders the server banner and the routed page beside the navigation, not inside it', () => {
    currentRoute.name = 'Mods'
    const wrapper = mountLayout()
    const banner = wrapper.find('server-unavailable-banner-stub')
    const page = wrapper.find('router-view-stub')

    expect(banner.exists()).toBe(true)
    expect(page.exists()).toBe(true)
    expect(spine(wrapper).element.contains(page.element)).toBe(false)
    expect(spine(wrapper).element.contains(banner.element)).toBe(false)

    wrapper.unmount()
  })

  it('hides the shell server banner on the home page because the banner alert owns it', () => {
    currentRoute.name = 'Accounts'
    const wrapper = mountLayout()

    expect(wrapper.find('server-unavailable-banner-stub').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-30: loads the shell account list without running the page init', () => {
    const wrapper = mountLayout()
    expect(accountsOptions).toContainEqual({ autoInit: false })
    wrapper.unmount()
  })

  it('TC-30: paints the shell with login-bg-form and drops the grid backdrop', () => {
    const source = layoutSource()

    expect(source).toContain('var(--login-bg-form)')
    expect(source).not.toContain('grid-backdrop')
  })

  it('TC-30: keeps a flexible body and a vertically scrollable sheet without horizontal scroll', () => {
    const style = styleSource(layoutSource())

    expect(style).toMatch(/min-height:\s*0/)
    expect(style).toMatch(/overflow-y:\s*(auto|scroll)/)
    expect(style).not.toMatch(/overflow-x:\s*(auto|scroll)/)
    expect(style).not.toMatch(/overflow:\s*(auto|scroll)\b/)
  })
})

describe('navigation view by width (TC-11)', () => {
  it('TC-11: shows only the spine at 992 and switches to only the bottom bar at 991', async () => {
    await setViewport(992, 900)
    const wrapper = mountLayout()

    expect(spine(wrapper).exists()).toBe(true)
    expect(bottomBar(wrapper).exists()).toBe(false)
    expect(titlebar(wrapper).props('view')).toBe('spine')

    await setViewport(991, 900)

    expect(bottomBar(wrapper).exists()).toBe(true)
    expect(spine(wrapper).exists()).toBe(false)
    expect(titlebar(wrapper).props('view')).toBe('bottom')
    expect(navViews(wrapper)).toBe(1)

    wrapper.unmount()
  })

  it('TC-11: hides the bottom bar labels from 575 downwards', async () => {
    await setViewport(991, 900)
    const labelled = mountLayout()
    expect(bottomBar(labelled).props('labels')).toBe(true)
    labelled.unmount()

    await setViewport(575, 900)
    const iconOnly = mountLayout()
    expect(bottomBar(iconOnly).props('labels')).toBe(false)
    iconOnly.unmount()
  })

  it('TC-11: passes the project tile from height 700 and the key below it', async () => {
    await setViewport(1440, 900)
    const tall = mountLayout()
    expect(spine(tall).props('projectDisplay')).toBe('tile')
    tall.unmount()

    await setViewport(1440, 640)
    const short = mountLayout()
    expect(spine(short).props('projectDisplay')).toBe('key')
    short.unmount()
  })
})

describe('navigation highlight by route (TC-31)', () => {
  it.each([
    ['SettingsLauncher', 'Лаунчер'],
    ['SettingsProject', 'Проект'],
    ['SettingsGame', 'Игра'],
    ['SettingsSkin', 'Внешний вид'],
    ['SettingsModel', 'Внешний вид'],
    ['SettingsAccount', 'Аккаунт'],
    ['Mods', 'Моды'],
    ['Debug', 'Дебаг'],
    ['Accounts', 'Главная'],
  ])('TC-31: %s marks %s as the single active row', (routeName, label) => {
    currentRoute.name = routeName
    const wrapper = mountLayout()

    expect(activeLabels(wrapper, 'spine')).toEqual([label])

    wrapper.unmount()
  })

  it('TC-31: a settings route marks the Настройки tab of the bottom bar', async () => {
    currentRoute.name = 'SettingsSkin'
    await setViewport(991, 900)
    const wrapper = mountLayout()

    expect(activeLabels(wrapper, 'bottom')).toContain('Настройки')

    wrapper.unmount()
  })
})

describe('navigation content (TC-36)', () => {
  it('TC-36: offers no Добавить профиль entry in the spine', () => {
    const wrapper = mountLayout()
    const items = spineItems(wrapper)

    expect(items.map((item) => item.label)).not.toContain('Добавить профиль')
    expect(items.map((item) => item.routeName)).not.toContain('AddProfile')

    wrapper.unmount()
  })

  it('TC-36: offers no Добавить профиль entry in the bottom bar', async () => {
    await setViewport(991, 900)
    const wrapper = mountLayout()
    const tabs = bottomTabs(wrapper)

    expect(tabs.map((tab) => tab.label)).not.toContain('Добавить профиль')
    expect(tabs.map((tab) => tab.key)).not.toContain('add-profile')

    wrapper.unmount()
  })

  it('reads the debug mode from the launcher config', () => {
    useCoreStore().patchLauncherConfig({ debugMode: false })
    const hidden = mountLayout()
    expect(spineItems(hidden).some((item) => item.routeName === 'Debug')).toBe(false)
    hidden.unmount()

    useCoreStore().patchLauncherConfig({ debugMode: true })
    const visible = mountLayout()
    expect(spineItems(visible).some((item) => item.routeName === 'Debug')).toBe(true)
    visible.unmount()
  })
})

describe('unsaved settings guard (TC-32)', () => {
  it('TC-32: leaves the unsaved-changes guard to the settings page', () => {
    expect(layoutSource()).not.toContain('beforeEach')
    expect(layoutSource()).not.toContain('useSettingsDirtyGuard')
  })

  it.each(['launcher', 'game'] as const)(
    'TC-32: leaving the dirty %s tab still goes through the router guard',
    (tab) => {
      currentRoute.name = tab === 'launcher' ? 'SettingsLauncher' : 'SettingsGame'
      useSettingsDirtyStore().setTabDirty(tab, true)
      const wrapper = mountLayout()

      requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('select', 'Mods')

      expect(routerPush).toHaveBeenCalledWith({ name: 'Mods' })
      expect(useSettingsDirtyStore().dirtyTabs).toContain(tab)

      wrapper.unmount()
    },
  )
})

describe('floating elements (TC-33)', () => {
  it('TC-33: declares the notification offsets on :root from the titlebar height and space-16', () => {
    const declarations = rootDeclarations(layoutSource())

    expect(declarations).toMatch(
      /--notification-offset-top:\s*calc\(\s*var\(--titlebar-height\)\s*\+\s*var\(--space-16\)\s*\)/,
    )
    expect(declarations).toMatch(/--notification-offset-right:\s*var\(--space-16\)/)
  })

  it('TC-33: leaves the tooltip, notification and confirm popup to the shared components', () => {
    const source = layoutSource()
    const template = source.match(/<template>([\s\S]*)<\/template>/)?.[1] ?? ''

    expect(template).not.toMatch(/<PushNotification|<Tooltip|<ConfirmPopup/)
    expect(source).not.toMatch(/\.tooltip\b|\.confirm-popup\b|\.push-notification\b/)
  })
})

describe('project switch (TC-34)', () => {
  it('TC-34: keeps the layout usable while a project switch is in flight', () => {
    isProjectSwitching.value = true
    const wrapper = mountLayout()

    expect(titlebar(wrapper).exists()).toBe(true)
    expect(navViews(wrapper)).toBe(1)
    expect(wrapper.find('router-view-stub').exists()).toBe(true)

    wrapper.unmount()
  })

  it('TC-34: hands the project choice to selectProject and keeps the shell after it settles', async () => {
    let finish: () => void = (): void => {}
    selectProject.mockImplementation(
      () => new Promise<void>((resolve) => {
        finish = resolve
      }),
    )
    await setViewport(991, 900)
    const wrapper = mountLayout()

    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-project', RECT)
    await nextTick()
    requireView(projectMenu(wrapper), 'Меню проекта не открылось').vm.$emit('select-project', 'Sunhaven')

    expect(selectProject).toHaveBeenCalledWith('Sunhaven')
    expect(titlebar(wrapper).exists()).toBe(true)
    expect(navViews(wrapper)).toBe(1)

    finish()
    await nextTick()

    expect(titlebar(wrapper).exists()).toBe(true)
    expect(navViews(wrapper)).toBe(1)

    wrapper.unmount()
  })
})

describe('theme switch (TC-35)', () => {
  it('TC-35: navigation stays available while the theme switch animation runs', async () => {
    themeIsSwitching.value = true
    const wrapper = mountLayout()

    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('select', 'Mods')
    expect(routerPush).toHaveBeenCalledWith({ name: 'Mods' })

    themeIsSwitching.value = false
    await nextTick()
    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('select', 'Debug')
    expect(routerPush).toHaveBeenCalledWith({ name: 'Debug' })

    wrapper.unmount()
  })
})

describe('menus and their actions (TC-38)', () => {
  it('TC-38: the spine footer opens the account menu with the saved accounts, selection and upward placement', async () => {
    const wrapper = mountLayout()

    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('open-account', RECT)
    await nextTick()

    expect(accountMenu(wrapper).exists()).toBe(true)
    expect(accountMenu(wrapper).props('accounts')).toEqual(ALL_LOGINS)
    expect(accountMenu(wrapper).props('selected')).toBe('Tekina')
    expect(accountMenu(wrapper).attributes('style') ?? '').toMatch(
      /bottom:\s*calc\(892px\s*\+\s*var\(--space-16\)\)/,
    )

    wrapper.unmount()
  })

  it('TC-38: the titlebar pills open both menus downwards in the bottom view', async () => {
    await setViewport(991, 900)
    const wrapper = mountLayout()

    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-account', RECT)
    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-project', RECT)
    await nextTick()

    expect(accountMenu(wrapper).attributes('style') ?? '').toMatch(/top:\s*calc\(36px/)
    expect(projectMenu(wrapper).attributes('style') ?? '').toMatch(/top:\s*calc\(36px/)

    wrapper.unmount()
  })

  it('opens the menus downward from the compact home toolbar even in spine view', () => {
    const source = layoutSource()
    expect(source).toContain('.home-toolbar__switch')
    expect(source).toContain("openAccountMenu: (rect: DOMRect): void => toggleAccountMenu(rect, 'down')")
    expect(source).toContain("openProjectMenu: (rect: DOMRect): void => toggleProjectMenu(rect, 'down')")
  })

  it('keeps only one menu open at a time', async () => {
    await setViewport(991, 900)
    const wrapper = mountLayout()
    const bar = requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm

    bar.$emit('open-account', RECT)
    bar.$emit('open-project', RECT)
    await nextTick()
    expect(accountMenu(wrapper).isVisible()).toBe(false)
    expect(projectMenu(wrapper).isVisible()).toBe(true)

    bar.$emit('open-account', RECT)
    await nextTick()
    expect(accountMenu(wrapper).isVisible()).toBe(true)
    expect(projectMenu(wrapper).exists()).toBe(false)

    wrapper.unmount()
  })

  it('closes the open menus on Escape and returns the focus to their anchor', async () => {
    await setViewport(991, 900)
    const wrapper = mountLayout()
    const anchor = document.createElement('button')
    document.body.appendChild(anchor)
    anchor.focus()
    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-account', RECT)
    await nextTick()
    expect(accountMenu(wrapper).isVisible()).toBe(true)

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await nextTick()

    expect(accountMenu(wrapper).isVisible()).toBe(false)
    expect(document.activeElement).toBe(anchor)

    anchor.remove()
    wrapper.unmount()
  })

  it('closes the settings menu when a bottom tab is selected', async () => {
    await setViewport(991, 900)
    const wrapper = mountLayout()
    const bar = bottomBar(wrapper)
    bar.vm.$emit('toggle-menu', true)
    await nextTick()
    expect(bar.props('menuOpen')).toBe(true)

    bar.vm.$emit('select', 'mods')
    await nextTick()

    expect(bar.props('menuOpen')).toBe(false)
    expect(routerPush).toHaveBeenCalledWith({ name: 'Mods' })

    wrapper.unmount()
  })

  it('passes the offline profile flag to the project menu', async () => {
    await setViewport(991, 900)
    const core = useCoreStore()
    core.setProjectConfig(makeProjectConfig({ projectName: 'Cordelia', online: false }))
    const wrapper = mountLayout()

    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-project', RECT)
    await nextTick()

    expect(projectMenu(wrapper).props('offlineProfile')).toBe(true)

    wrapper.unmount()
  })

  it('TC-38: the account menu delegates selection and deletion, the deletion keeps its confirmation', async () => {
    const wrapper = mountLayout()
    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('open-account', RECT)
    await nextTick()

    requireView(accountMenu(wrapper), 'Меню аккаунта не открылось').vm.$emit('open-account', 'Notch')
    expect(handleSelect).toHaveBeenCalledWith('Notch')

    requireView(accountMenu(wrapper), 'Меню аккаунта не открылось').vm.$emit('delete-account', 'Liadon')
    expect(handleDeleteAccount).toHaveBeenCalledWith('Liadon')
    expect(deleteAccount).not.toHaveBeenCalled()
    expect(useNotificationStore().popupVisible).toBe(false)

    wrapper.unmount()
  })

  it('TC-38: the new account entry opens the Accounts page with the login form', async () => {
    currentRoute.name = 'Mods'
    const wrapper = mountLayout()
    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('open-account', RECT)
    await nextTick()

    requireView(accountMenu(wrapper), 'Меню аккаунта не открылось').vm.$emit('enter-new')

    expect(routerPush).toHaveBeenCalledWith({ name: 'Accounts' })
    expect(showLoginForm).toHaveBeenCalled()

    wrapper.unmount()
  })

  it('TC-20: marks the active settings section in the bottom bar menu', async () => {
    currentRoute.name = 'SettingsLauncher'
    await setViewport(991, 900)
    const wrapper = mountLayout()
    const items = bottomBar(wrapper).props('settingsItems') as (SettingsSourceItem & { active?: boolean })[]
    const active = items.filter((item) => item.active === true).map((item) => item.label)

    expect(active).toEqual(['Лаунчер'])

    wrapper.unmount()
  })

  it('TC-23: opens the project menu down at the pill left edge minus 10 and the account menu at the right edge', async () => {
    const pillRect = {
      x: 200,
      y: 8,
      width: 100,
      height: 28,
      top: 8,
      right: 300,
      bottom: 36,
      left: 200,
      toJSON: (): Record<string, never> => ({}),
    } as DOMRect
    await setViewport(960, 640)
    const wrapper = mountLayout()

    const bar = requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm
    bar.$emit('open-project', pillRect)
    await nextTick()
    const projectLeft = /(?:^|;)\s*left:\s*(?:calc\()?(-?\d+(?:\.\d+)?)px/.exec(projectMenu(wrapper).attributes('style') ?? '')

    bar.$emit('open-account', pillRect)
    await nextTick()
    const accountRight = /(?:^|;)\s*right:\s*(?:calc\()?(\d+(?:\.\d+)?)px/.exec(accountMenu(wrapper).attributes('style') ?? '')
    expect(Number(projectLeft?.[1])).toBe(190)
    expect(Number(accountRight?.[1])).toBe(660)

    wrapper.unmount()
  })

  it('TC-23: opens the spine menus 16 above the anchor', async () => {
    const wrapper = mountLayout()
    const anchor = document.createElement('button')
    anchor.className = 'spine__project-tile'
    anchor.getBoundingClientRect = (): DOMRect => RECT
    spine(wrapper).element.appendChild(anchor)

    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('open-account', RECT)
    requireView(spine(wrapper), 'Spine не смонтирован в оболочке').vm.$emit('open-project')
    await nextTick()

    expect(accountMenu(wrapper).attributes('style') ?? '').toMatch(/bottom:\s*calc\(892px\s*\+\s*var\(--space-16\)\)/)
    expect(projectMenu(wrapper).attributes('style') ?? '').toMatch(/bottom:\s*calc\(892px\s*\+\s*var\(--space-16\)\)/)

    wrapper.unmount()
  })

  it('TC-38: the project menu lists the projects and delegates the choice to selectProject', async () => {
    await setViewport(991, 900)
    const wrapper = mountLayout()

    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-project', RECT)
    await nextTick()

    expect(projectMenu(wrapper).props('projects')).toEqual(ALL_PROJECTS)
    expect(projectMenu(wrapper).props('current')).toBe('Cordelia')

    requireView(projectMenu(wrapper), 'Меню проекта не открылось').vm.$emit('select-project', 'Sandbox')
    expect(selectProject).toHaveBeenCalledWith('Sandbox')

    wrapper.unmount()
  })
})

describe('no projects (TC-43)', () => {
  it('TC-43: keeps the titlebar and navigation, shows NoProjectsState and opens no project menu', async () => {
    const core = useCoreStore()
    setProjectScope(core, '', [])
    const wrapper = mountLayout()

    expect(titlebar(wrapper).exists()).toBe(true)
    expect(navViews(wrapper)).toBe(1)
    expect(spineItems(wrapper).length).toBeGreaterThan(0)
    expect(wrapper.find('.no-projects-state').exists()).toBe(true)

    requireView(titlebar(wrapper), 'Titlebar не смонтирован в оболочке').vm.$emit('open-project', RECT)
    await nextTick()

    expect(projectMenu(wrapper).exists()).toBe(false)

    wrapper.unmount()
  })
})

describe('mods updates badge (TC-18)', () => {
  it('TC-18: reads the spine badge count from modrinthUpdatesStore', async () => {
    useModrinthUpdatesStore().setCount('Cordelia', 3)
    await setViewport(1440, 900)
    const wrapper = mountLayout()

    expect(modsSpineItem(wrapper)?.badgeCount).toBe(3)

    wrapper.unmount()
  })

  it('TC-18: reads the bottom bar badge count from modrinthUpdatesStore', async () => {
    useModrinthUpdatesStore().setCount('Cordelia', 2)
    await setViewport(991, 900)
    const wrapper = mountLayout()

    expect(modsBottomTab(wrapper)?.badgeCount).toBe(2)

    wrapper.unmount()
  })

  it('TC-18: passes zero when there is nothing to update', async () => {
    useModrinthUpdatesStore().setCount('Cordelia', 0)
    await setViewport(1440, 900)
    const spineLayout = mountLayout()
    expect(modsSpineItem(spineLayout)?.badgeCount).toBe(0)
    spineLayout.unmount()

    await setViewport(991, 900)
    const bottomLayout = mountLayout()
    expect(modsBottomTab(bottomLayout)?.badgeCount).toBe(0)
    bottomLayout.unmount()
  })

  it('TC-18: updates the badge count when the store changes and fades at zero', async () => {
    const store = useModrinthUpdatesStore()
    await setViewport(1440, 900)
    const wrapper = mountLayout()

    expect(modsSpineItem(wrapper)?.badgeCount).toBe(0)
    store.setCount('Cordelia', 5)
    await nextTick()
    expect(modsSpineItem(wrapper)?.badgeCount).toBe(5)
    store.setCount('Cordelia', 0)
    await nextTick()
    expect(modsSpineItem(wrapper)?.badgeCount).toBe(0)

    wrapper.unmount()
  })

  it('TC-19: the Моды badge goes out when the updates store is reset', async () => {
    const store = useModrinthUpdatesStore()
    store.setCount('Cordelia', 4)
    await setViewport(991, 900)
    const wrapper = mountLayout()

    expect(modsBottomTab(wrapper)?.badgeCount).toBe(4)
    store.reset('Cordelia')
    await nextTick()
    expect(modsBottomTab(wrapper)?.badgeCount).toBe(0)

    wrapper.unmount()
  })
})

describe('widgets barrel (TC-38)', () => {
  it('exports the five shell components', async () => {
    const widgets = await import('@/03-widgets')

    for (const name of ['Titlebar', 'Spine', 'BottomBar', 'AccountMenu', 'ProjectMenu']) {
      expect(widgets).toHaveProperty(name)
    }
  })
})
