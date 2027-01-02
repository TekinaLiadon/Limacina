import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { generateIdenticon, type SessionInfo } from '@/06-shared'
import type { AuthSubTab, LoginForm, RegisterForm } from '../core/types'
import { AUTH_LOGIN_TAB } from '../core/authPolicy'
import { useCoreStore } from '../core/coreStore'

export const useAccountsStore = defineStore('accounts', () => {
  const coreStore = useCoreStore()
  const isLoading = ref<boolean>(false)
  const errorMessage = ref<string>('')
  const loginsByProject = ref<Record<string, string[]>>({})
  const logins = computed<string[]>(() => loginsByProject.value[coreStore.currentProject] ?? [])
  const loginsError = ref<string>('')
  const isLoginsLoading = ref<boolean>(false)
  const selectedUsername = ref<string>('')

  const authLoading = ref<boolean>(false)
  const authError = ref<string>('')
  const loginFormData = ref<LoginForm>({ username: '', password: '', rememberMe: false })
  const registerFormData = ref<RegisterForm>({ login: '', password: '', confirmPassword: '' })

  const session = ref<SessionInfo | null>(null)
  const isLoggedIn = computed((): boolean => session.value !== null)
  const currentUsername = computed((): string => {
    if (session.value !== null) return session.value.username
    if (selectedUsername.value !== '') return selectedUsername.value
    return logins.value[0] ?? ''
  })
  const currentIdenticon = computed((): string => {
    if (currentUsername.value === '') return ''
    return generateIdenticon(currentUsername.value)
  })

  const showAuthForm = ref<boolean>(false)
  const activeSubTab = ref<AuthSubTab>(AUTH_LOGIN_TAB)

  function setLogins(project: string, entries: string[]): void {
    loginsByProject.value = { ...loginsByProject.value, [project]: [...entries] }
  }

  function applySession(nextSession: SessionInfo): void {
    errorMessage.value = ''
    session.value = nextSession
    selectedUsername.value = nextSession.username
  }

  function clearSessionState(): void {
    errorMessage.value = ''
    session.value = null
  }

  function closeAuthForm(): void {
    showAuthForm.value = false
    loginFormData.value.password = ''
    registerFormData.value.password = ''
    registerFormData.value.confirmPassword = ''
  }

  function reset(): void {
    isLoading.value = false
    errorMessage.value = ''
    loginsByProject.value = {}
    loginsError.value = ''
    isLoginsLoading.value = false
    selectedUsername.value = ''
    authLoading.value = false
    authError.value = ''
    loginFormData.value = { username: '', password: '', rememberMe: false }
    registerFormData.value = { login: '', password: '', confirmPassword: '' }
    closeAuthForm()
    activeSubTab.value = AUTH_LOGIN_TAB
  }

  return {
    isLoading,
    errorMessage,
    logins,
    loginsError,
    isLoginsLoading,
    selectedUsername,
    authLoading,
    authError,
    loginFormData,
    registerFormData,
    isLoggedIn,
    currentUsername,
    currentIdenticon,
    session,
    showAuthForm,
    activeSubTab,
    setLogins,
    applySession,
    clearSessionState,
    closeAuthForm,
    reset,
  }
})
