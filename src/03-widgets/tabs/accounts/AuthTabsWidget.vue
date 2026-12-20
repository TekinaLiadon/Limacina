<script setup lang="ts">
import { computed } from 'vue'
import { Checkbox, Input, SegmentedControl, type SegmentedOption } from '@/06-shared'
import { useAuth, useOfflineLogin } from '@/04-features'
import AuthForm from '@/03-widgets/tabs/login/AuthForm.vue'
import { AUTH_LOGIN_TAB, AUTH_REGISTER_TAB, MIN_LOGIN_LENGTH, MIN_PASSWORD_LENGTH, minLengthMessage, type AuthSubTab } from '@/05-entities'

const props = defineProps<{
  activeTab: AuthSubTab
  showBack?: boolean
}>()

const emit = defineEmits<{
  'update:activeTab': [tab: AuthSubTab]
  'back': []
}>()

const {
  isLoading,
  errorMessage,
  clearError,
  logins,
  loginFormData,
  registerFormData,
  passwordsMatch,
  isLoginValid: isServerLoginValid,
  isRegisterValid,
  registerLoginHint,
  registerPasswordHint,
  submitLogin,
  handleRegister,
} = useAuth()

const { isOffline, isLoginValid, handleLogin } = useOfflineLogin({
  isLoginValid: isServerLoginValid,
  submitLogin,
})

const tabs: SegmentedOption<AuthSubTab>[] = [
  { value: AUTH_LOGIN_TAB, label: 'Вход' },
  { value: AUTH_REGISTER_TAB, label: 'Регистрация' },
]

const showTabs = computed((): boolean => !isOffline.value)
const currentTab = computed((): AuthSubTab => (isOffline.value ? AUTH_LOGIN_TAB : props.activeTab))
const isLoginTab = computed((): boolean => currentTab.value === AUTH_LOGIN_TAB)

const loginUsernameHint = computed((): string => {
  const username = loginFormData.value.username.trim()
  if (username === '' || username.length >= MIN_LOGIN_LENGTH) return ''
  return `Логин: ${minLengthMessage(MIN_LOGIN_LENGTH)}`
})

const loginPasswordHint = computed((): string => {
  const { password } = loginFormData.value
  if (password === '' || password.length >= MIN_PASSWORD_LENGTH) return ''
  return `Пароль: ${minLengthMessage(MIN_PASSWORD_LENGTH)}`
})

const formUsername = computed<string>({
  get: (): string => (isLoginTab.value ? loginFormData.value.username : registerFormData.value.login),
  set: (value: string): void => {
    if (isLoginTab.value) {
      loginFormData.value.username = value
      return
    }
    registerFormData.value.login = value
  },
})

const formPassword = computed<string>({
  get: (): string => (isLoginTab.value ? loginFormData.value.password : registerFormData.value.password),
  set: (value: string): void => {
    if (isLoginTab.value) {
      loginFormData.value.password = value
      return
    }
    registerFormData.value.password = value
  },
})

const formSubmitLabel = computed((): string => {
  if (isOffline.value) return 'Играть'
  return isLoginTab.value ? 'Войти' : 'Зарегистрироваться'
})

const formIsDisabled = computed((): boolean => (isLoginTab.value ? !isLoginValid.value : !isRegisterValid.value))
const formUsernamePlaceholder = computed((): string => (isLoginTab.value ? '' : 'Логин'))
const formUsernameList = computed((): string[] => (isLoginTab.value ? logins.value : []))
const formUsernameHint = computed((): string => (isLoginTab.value ? loginUsernameHint.value : registerLoginHint.value ?? ''))
const formPasswordHint = computed((): string => (isLoginTab.value ? loginPasswordHint.value : registerPasswordHint.value ?? ''))

const switchTab = (tab: AuthSubTab): void => {
  clearError()
  emit('update:activeTab', tab)
}

const handleAuthSubmit = (): void => {
  if (isLoginTab.value) {
    void handleLogin()
    return
  }
  void handleRegister()
}

const authTabPanelId = 'auth-tabs-content'

const tabId = (key: AuthSubTab): string => `auth-tab-${key}`
</script>

<template>
  <div
    :id="authTabPanelId"
    class="auth-tabs"
    role="tabpanel"
    :aria-labelledby="tabId(currentTab)"
  >
    <AuthForm
      v-model:username="formUsername"
      v-model:password="formPassword"
      :submit-label="formSubmitLabel"
      :is-loading="isLoading"
      :is-disabled="formIsDisabled"
      :is-back="showBack ?? false"
      :hide-password="isOffline"
      :error-message="errorMessage"
      :username-placeholder="formUsernamePlaceholder"
      :username-list="formUsernameList"
      :username-hint="formUsernameHint"
      :password-hint="formPasswordHint"
      @submit="handleAuthSubmit"
      @back="emit('back')"
    >
      <template #tabs>
        <SegmentedControl
          v-if="showTabs"
          class="auth-tabs__tabs"
          semantics="tabs"
          aria-label="Авторизация"
          :panel-id="authTabPanelId"
          id-prefix="auth-tab"
          :options="tabs"
          :model-value="currentTab"
          :disabled="isLoading"
          @update:model-value="switchTab"
        />
      </template>

      <Checkbox
        v-if="isLoginTab"
        v-model="loginFormData.rememberMe"
        class="auth-tabs__remember"
        label="Сохранить данные"
      />

      <div v-else class="auth-tabs__field">
        <Input
          :model-value="registerFormData.confirmPassword"
          label="Повторите пароль"
          type="password"
          :disabled="isLoading"
          @update:model-value="registerFormData.confirmPassword = $event"
        />
        <span v-if="!passwordsMatch" class="auth-tabs__error">Пароли не совпадают</span>
      </div>
    </AuthForm>
  </div>
</template>

<style lang="scss">
.auth-tabs {
  display: flex;
  flex-direction: column;
  width: 100%;

  &__tabs {
    align-self: flex-start;
    margin-top: calc(var(--space-12) + var(--space-2));
  }

  &__remember {
    align-self: flex-start;
    margin-top: calc(var(--space-8) + var(--space-2));
  }

  &__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin-top: var(--space-12);
  }

  &__error {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    text-align: left;
    color: var(--error);
  }
}
</style>
