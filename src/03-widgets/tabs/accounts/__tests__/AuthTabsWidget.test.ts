import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { computed, nextTick, ref } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import AuthTabsWidget from '../AuthTabsWidget.vue'
import LaunchScene from '../LaunchScene.vue'
import { SegmentedControl, type SessionInfo } from '@/06-shared'
import {
  AUTH_LOGIN_TAB,
  AUTH_REGISTER_TAB,
  useAccountsStore,
  useCoreStore,
  useLaunchStore,
  useNotificationStore,
  useServerStore,
  type AuthSubTab,
} from '@/05-entities'
import { useAccountsPage } from '@/04-features'
import { authLogin, authLogins, authRegister, getSessionInfo } from '@/06-shared/api'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig, setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  authLogin: vi.fn(),
  authRegister: vi.fn(),
  authLogins: vi.fn(),
  authRefresh: vi.fn(),
  getSessionInfo: vi.fn(),
}))

const prepareProject = (online: boolean): void => {
  setActivePinia(createPinia())
  seedProjectConfig(useCoreStore(), makeProjectConfig({ projectName: 'Alpha', mcVersion: '1.21.1', minMemory: '512M', maxMemory: '2048M', online }))
}

const mountWidget = (attach = false) => {
  const options = attach
    ? { props: { activeTab: AUTH_LOGIN_TAB }, attachTo: document.body }
    : { props: { activeTab: AUTH_LOGIN_TAB } }
  return mount(AuthTabsWidget, options)
}

const normalize = (text: string): string => text.replace(/\s+/g, ' ').trim()

const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))
  if (!match?.[1]) throw new Error(`Токен ${name} не найден в colors.scss`)
  return match[1].trim()
}

const compiledProjectBannerStyle = (): string => {
  const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/ProjectBanner.vue'), 'utf-8')
  const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
  const scss = style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/')
  return compileString(scss, { loadPaths: [process.cwd()] }).css
}

const prepareAuthProject = (options: {
  online?: boolean
  logins?: string[]
  showAuthForm?: boolean
  activeSubTab?: AuthSubTab
  session?: SessionInfo | null
} = {}) => {
  const {
    online = true,
    logins = [],
    showAuthForm = false,
    activeSubTab = AUTH_LOGIN_TAB,
    session = null,
  } = options
  setActivePinia(createPinia())
  const core = useCoreStore()
  setProjectScope(core, 'proj', ['proj'])
  core.setProjectConfig(makeProjectConfig({ projectName: 'proj', online }))
  const accounts = useAccountsStore()
  accounts.setLogins('proj', [...logins])
  accounts.showAuthForm = showAuthForm
  accounts.activeSubTab = activeSubTab
  accounts.session = session
  accounts.selectedUsername = ''
  return accounts
}

const mountStoreBoundWidget = () => {
  const wrapper = mount({
    components: { AuthTabsWidget },
    setup: () => {
      const store = useAccountsStore()
      const tab = computed<AuthSubTab>({
        get: (): AuthSubTab => store.activeSubTab,
        set: (value: AuthSubTab): void => {
          store.activeSubTab = value
        },
      })
      return { tab }
    },
    template: '<AuthTabsWidget v-model:active-tab="tab" />',
  })
  return wrapper
}

const mountHome = () => {
  const wrapper = mount({
    components: { LaunchScene },
    setup: () => {
      const page = useAccountsPage({ withReadiness: false, withCharacter: false })
      const accounts = useAccountsStore()
      const launch = useLaunchStore()
      const server = useServerStore()
      return { ...page, accounts, launch, server }
    },
    template: `
      <LaunchScene
        v-model:active-tab="activeSubTab"
        :username="sceneUsername"
        :has-session="accounts.isLoggedIn"
        :is-loading="isLoading"
        :is-launching="isLaunching"
        :is-cancel-pending="isCancelPending"
        :is-interrupted="launchInterrupted"
        :progress="activeProgress"
        :steps="launchSteps"
        :session-usernames="launch.gameUsernames"
        :session-view-dismissed="sessionViewDismissed"
        :server-offline="isServerOffline"
        :login-error="loginError"
        :select-error="errorMessage"
        :logins-error="loginsError"
        :show-auth="showAuth"
        :show-back="showBack"
        project-name="Cordelia"
        version-line="Minecraft 1.21.4 с Fabric"
        :server-status="server.serverStatus"
        :width="1000"
        :nodes="[]"
        :is-single-profile="false"
        @auth-back="goToAccounts"
        @cancel="goToAccounts"
        @back-to-accounts="dismissSessionView"
      />
    `,
  })
  return wrapper
}

const textInputs = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement>[] =>
  wrapper.findAll<HTMLInputElement>('input').filter((input) => input.attributes('type') !== 'checkbox')

const usernameInput = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> => {
  const input = textInputs(wrapper).find((item) => item.attributes('type') !== 'password')
  if (!input) throw new Error('Поле логина не найдено')
  return input
}

const passwordInputs = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement>[] =>
  wrapper.findAll<HTMLInputElement>('input[type="password"]')

const passwordInput = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement> => {
  const [input] = passwordInputs(wrapper)
  if (!input) throw new Error('Поле пароля не найдено')
  return input
}

const findButton = (wrapper: VueWrapper, text: string): DOMWrapper<HTMLButtonElement> => {
  const button = wrapper.findAll<HTMLButtonElement>('button').find((item) => normalize(item.text()) === text)
  if (!button) throw new Error(`Кнопка «${text}» не найдена`)
  return button
}

const hasButton = (wrapper: VueWrapper, text: string): boolean =>
  wrapper.findAll('button').some((item) => normalize(item.text()) === text)

const labelAndInput = (wrapper: VueWrapper, labelText: string) => {
  const label = wrapper.findAll('label').find((item) => normalize(item.text()) === labelText)
  if (!label) throw new Error(`Подпись поля «${labelText}» не найдена`)
  const id = label.attributes('for')
  if (!id) throw new Error(`Подпись «${labelText}» не связана с полем через for`)
  const input = wrapper.findAll<HTMLInputElement>('input').find((item) => item.attributes('id') === id)
  if (!input) throw new Error(`Поле для подписи «${labelText}» не найдено`)
  return { label, input }
}

const requireTextLeaf = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const element = wrapper
    .findAll('*')
    .find((item) => item.element.children.length === 0 && normalize(item.text()).includes(text))
  if (!element) throw new Error(`Текст «${text}» не найден`)
  return element
}

const fillLoginForm = async (wrapper: VueWrapper, username = 'abcd', password = '123456'): Promise<void> => {
  await usernameInput(wrapper).setValue(username)
  await passwordInput(wrapper).setValue(password)
  await nextTick()
}

describe('AuthTabsWidget', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  beforeEach((): void => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.mocked(authLogin).mockReset().mockResolvedValue(undefined)
    vi.mocked(authRegister).mockReset().mockResolvedValue(undefined)
    vi.mocked(authLogins).mockReset().mockResolvedValue([])
    vi.mocked(getSessionInfo).mockReset().mockResolvedValue(null)
  })

  it('shows the save-data checkbox for an offline project', () => {
    prepareProject(false)
    const wrapper = mountWidget()

    expect(wrapper.find('.checkbox').exists()).toBe(true)
    expect(wrapper.find('.checkbox__label').text()).toBe('Сохранить данные')
    expect(wrapper.text()).not.toContain('Регистрация')

    wrapper.unmount()
  })

  it('shows the save-data checkbox for an online project', () => {
    prepareProject(true)
    const wrapper = mountWidget()

    expect(wrapper.find('.checkbox').exists()).toBe(true)

    wrapper.unmount()
  })

  it('exposes the auth switcher as a tablist with a roving tabindex and a labelled panel', () => {
    prepareProject(true)
    const wrapper = mountWidget(true)

    const tablist = wrapper.find('[role="tablist"]')
    expect(tablist.attributes('aria-label')).toBe('Авторизация')

    const tabs = wrapper.findAll('[role="tab"]')
    expect(tabs).toHaveLength(2)
    expect(tabs[0]?.attributes('aria-selected')).toBe('true')
    expect(tabs[0]?.attributes('tabindex')).toBe('0')
    expect(tabs[1]?.attributes('aria-selected')).toBe('false')
    expect(tabs[1]?.attributes('tabindex')).toBe('-1')

    const panel = wrapper.find('[role="tabpanel"]')
    expect(panel.attributes('aria-labelledby')).toBe(tabs[0]?.attributes('id'))
    expect(tabs[0]?.attributes('id')).toBe('auth-tab-login')

    const control = wrapper.findComponent(SegmentedControl)
    expect(control.exists()).toBe(true)
    const controlProps = control.vm.$props as unknown as Record<string, unknown>
    expect(controlProps.semantics).toBe('tabs')
    expect(controlProps.ariaLabel).toBe('Авторизация')
    expect(controlProps.panelId).toBe('auth-tabs-content')
    expect(controlProps.disabled).toBe(false)

    wrapper.unmount()
  })

  it('moves roving focus with arrows and switches the auth tab along with it', async () => {
    prepareProject(true)
    const wrapper = mount({
      components: { AuthTabsWidget },
      setup: () => ({ tab: ref<string>(AUTH_LOGIN_TAB) }),
      template: '<AuthTabsWidget v-model:active-tab="tab" />',
    }, { attachTo: document.body })

    const loginTab = wrapper.get('#auth-tab-login')
    ;(loginTab.element as HTMLElement).focus()

    await loginTab.trigger('keydown', { key: 'ArrowRight' })

    expect(document.activeElement?.id).toBe('auth-tab-register')
    expect(wrapper.get('#auth-tab-register').attributes('aria-selected')).toBe('true')
    expect(wrapper.get('#auth-tab-register').attributes('tabindex')).toBe('0')
    expect(wrapper.get('#auth-tab-login').attributes('aria-selected')).toBe('false')

    wrapper.unmount()
  })

  it('TC-7: shows Логин, Пароль and Повторите пароль labels on the registration tab and blocks registration with a mismatch note', async () => {
    prepareAuthProject({ online: true })
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_REGISTER_TAB } })

    const loginField = labelAndInput(wrapper, 'Логин')
    const passwordField = labelAndInput(wrapper, 'Пароль')
    const confirmField = labelAndInput(wrapper, 'Повторите пароль')
    for (const field of [loginField, passwordField, confirmField]) {
      expect(field.label.element.compareDocumentPosition(field.input.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    }
    expect(passwordField.input.attributes('type')).toBe('password')
    expect(confirmField.input.attributes('type')).toBe('password')

    await loginField.input.setValue('newuser')
    await passwordField.input.setValue('123456')
    await confirmField.input.setValue('123457')
    await nextTick()

    const mismatch = requireTextLeaf(wrapper, 'Пароли не совпадают')
    expect(confirmField.input.element.compareDocumentPosition(mismatch.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    const submit = findButton(wrapper, 'Зарегистрироваться')
    expect(submit.attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('TC-8: registers valid fields, notifies about administrator approval and returns the form to the login tab', async () => {
    const accounts = prepareAuthProject({ online: true, activeSubTab: AUTH_REGISTER_TAB })
    vi.mocked(authRegister).mockResolvedValue(undefined)
    vi.mocked(authLogins).mockResolvedValue([])
    const wrapper = mountStoreBoundWidget()

    const fields = textInputs(wrapper)
    const loginField = fields.find((item) => item.attributes('type') !== 'password')
    const [passwordField, confirmField] = passwordInputs(wrapper)
    if (!loginField || !passwordField || !confirmField) throw new Error('Поля регистрации не найдены')
    await loginField.setValue('newuser')
    await passwordField.setValue('123456')
    await confirmField.setValue('123456')
    await nextTick()

    await wrapper.get('form').trigger('submit')
    await flushPromises()

    expect(authRegister).toHaveBeenCalledWith('proj', 'newuser', '123456')
    expect(useNotificationStore().message).toContain('Ожидайте одобрения администратора')
    expect(accounts.activeSubTab).toBe(AUTH_LOGIN_TAB)
    const tabs = wrapper.findAll('[role="tab"]')
    const loginTab = tabs.find((tab) => normalize(tab.text()) === 'Вход')
    const registerTab = tabs.find((tab) => normalize(tab.text()) === 'Регистрация')
    expect(loginTab?.attributes('aria-selected')).toBe('true')
    expect(registerTab?.attributes('aria-selected')).toBe('false')
    expect(passwordInputs(wrapper)).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-9: clears the error on a tab switch while keeping the entered login and password', async () => {
    const accounts = prepareAuthProject({ online: true })
    const serverError = 'Ошибка входа для проверки'
    vi.mocked(authLogin).mockRejectedValueOnce({ code: 'bad_credentials', message: serverError })
    const wrapper = mountStoreBoundWidget()
    await fillLoginForm(wrapper)

    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(wrapper.text()).toContain(serverError)

    const registerTab = wrapper.findAll('[role="tab"]').find((tab) => normalize(tab.text()) === 'Регистрация')
    if (!registerTab) throw new Error('Вкладка Регистрация не найдена')
    await registerTab.trigger('click')
    await nextTick()
    expect(accounts.activeSubTab).toBe(AUTH_REGISTER_TAB)
    expect(accounts.authError).toBe('')
    expect(wrapper.text()).not.toContain(serverError)

    const loginTab = wrapper.findAll('[role="tab"]').find((tab) => normalize(tab.text()) === 'Вход')
    if (!loginTab) throw new Error('Вкладка Вход не найдена')
    await loginTab.trigger('click')
    await nextTick()
    expect((usernameInput(wrapper).element as HTMLInputElement).value).toBe('abcd')
    expect((passwordInput(wrapper).element as HTMLInputElement).value).toBe('123456')

    wrapper.unmount()
  })

  it('TC-10: shows the button loading state, disables fields and tabs and ignores repeated submits while the request is running', async () => {
    prepareAuthProject({ online: true })
    let releaseLogin: () => void = () => {}
    vi.mocked(authLogin).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseLogin = resolve
        }),
    )
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })
    await fillLoginForm(wrapper)

    await wrapper.get('form').trigger('submit')
    await nextTick()

    const submit = findButton(wrapper, 'Войти')
    expect(submit.attributes('aria-busy')).toBe('true')
    expect(submit.attributes('disabled')).toBeDefined()
    expect(submit.find('.btn__spinner').exists()).toBe(true)
    expect(usernameInput(wrapper).attributes('disabled')).toBeDefined()
    expect(passwordInput(wrapper).attributes('disabled')).toBeDefined()
    const tabs = wrapper.findAll('[role="tab"]')
    expect(tabs).toHaveLength(2)
    for (const tab of tabs) {
      const disabled = tab.attributes('disabled') !== undefined || tab.attributes('aria-disabled') === 'true'
      expect(disabled).toBe(true)
    }

    await submit.trigger('click')
    await wrapper.get('form').trigger('submit')
    expect(authLogin).toHaveBeenCalledTimes(1)

    releaseLogin()
    await flushPromises()
    wrapper.unmount()
  })

  it('TC-13: sends rememberMe from the save-data checkbox and false while it is unchecked', async () => {
    prepareAuthProject({ online: true })
    vi.mocked(authLogin).mockRejectedValue(new Error('ошибка входа'))
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })
    await fillLoginForm(wrapper, 'alice', 'password')
    const checkbox = wrapper.find('input[type="checkbox"]')
    expect((checkbox.element as HTMLInputElement).checked).toBe(false)

    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(authLogin).toHaveBeenLastCalledWith('proj', 'alice', 'password', false)

    await checkbox.setValue(true)
    expect(useAccountsStore().loginFormData.rememberMe).toBe(true)
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(authLogin).toHaveBeenLastCalledWith('proj', 'alice', 'password', true)
    expect(vi.mocked(authLogin).mock.calls.map((call) => call[3])).toEqual([false, true])

    wrapper.unmount()
  })

  it('TC-16: hides tabs and the password field for a single profile, labels login as Играть and keeps the checkbox', () => {
    prepareAuthProject({ online: false })
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })

    expect(wrapper.find('[role="tablist"]').exists()).toBe(false)
    expect(wrapper.findAll('[role="tab"]')).toHaveLength(0)
    expect(passwordInputs(wrapper)).toHaveLength(0)
    expect(wrapper.findAll('label').some((label) => normalize(label.text()) === 'Пароль')).toBe(false)
    expect(findButton(wrapper, 'Играть')).toBeDefined()
    expect(hasButton(wrapper, 'Войти')).toBe(false)
    expect(wrapper.find('input[type="checkbox"]').exists()).toBe(true)
    expect(wrapper.findAll('label').some((label) => normalize(label.text()).includes('Сохранить данные'))).toBe(true)

    wrapper.unmount()
  })

  it('TC-18: keeps the nickname field usable and shows no suggestions for an empty saved login list', async () => {
    prepareAuthProject({ online: true, logins: [] })
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })
    const username = usernameInput(wrapper)

    await username.trigger('focus')
    await nextTick()
    expect(wrapper.find('[role="listbox"]').exists()).toBe(false)
    expect(wrapper.findAll('.input__dropdown-item')).toHaveLength(0)

    await fillLoginForm(wrapper)
    const submit = findButton(wrapper, 'Войти')
    expect(submit.attributes('disabled')).toBeUndefined()
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(authLogin).toHaveBeenCalledWith('proj', 'abcd', '123456', false)

    wrapper.unmount()
  })

  it('TC-19: prefills the nickname field with the saved login when no account is selected and no login was typed', async () => {
    const accounts = prepareAuthProject({ online: true, logins: ['alice', 'bob'] })
    expect(accounts.selectedUsername).toBe('')
    expect(accounts.isLoggedIn).toBe(false)
    expect(accounts.loginFormData.username).toBe('')
    const wrapper = mount(AuthTabsWidget, { props: { activeTab: AUTH_LOGIN_TAB } })

    await nextTick()
    expect((usernameInput(wrapper).element as HTMLInputElement).value).toBe('alice')

    wrapper.unmount()
  })

  it('TC-12: returns from the login state to the account list so the banner loses the auth slot and gets the 300 height back', async () => {
    prepareAuthProject({ online: true, logins: ['alice'], showAuthForm: true })
    vi.mocked(authLogins).mockResolvedValue(['alice'])
    vi.mocked(getSessionInfo).mockResolvedValue(null)
    const wrapper = mountHome()
    await flushPromises()
    await vi.waitFor(() => expect(wrapper.find('.auth-tabs').exists()).toBe(true))

    expect(wrapper.get('.project-banner__card').classes()).toContain('project-banner__card--auth')
    expect(wrapper.find('.auth-tabs').exists()).toBe(true)

    const back = wrapper.findAll('button').find((button) => normalize(button.text()) === 'Назад к аккаунтам')
    if (!back) throw new Error('Кнопка «Назад к аккаунтам» не найдена')
    await back.trigger('click')
    await flushPromises()
    await nextTick()

    expect(wrapper.find('.auth-tabs').exists()).toBe(false)
    expect(wrapper.get('.project-banner__card').classes()).not.toContain('project-banner__card--auth')
    expect(wrapper.get('.project-banner__title').text()).toBe('Cordelia')
    expect(wrapper.find('.home-toolbar').exists()).toBe(true)
    expect(tokenValue('--home-banner-height')).toBe('300px')
    expect(tokenValue('--home-banner-height-auth')).toBe('484px')
    expect(compiledProjectBannerStyle()).toMatch(/\.project-banner__card\s*\{[^}]*height:\s*var\(--home-banner-height\)/s)

    wrapper.unmount()
  })
})
