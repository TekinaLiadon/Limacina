<script setup lang="ts">
import { computed } from 'vue'
import { Checkbox, Input, SegmentedControl, type SegmentedOption } from '@/06-shared'
import { useAuth } from '@/04-features'
import AuthForm from '@/03-widgets/tabs/login/AuthForm.vue'
import { AUTH_LOGIN_TAB, AUTH_REGISTER_TAB, type AuthSubTab } from '@/05-entities'

const props = defineProps<{
  activeTab: AuthSubTab
  showBack?: boolean
}>()

const emit = defineEmits<{
  'update:activeTab': [tab: AuthSubTab]
  'back': []
}>()

const {
  isLoading, errorMessage, clearError, logins, loginFormData, registerFormData,
  passwordsMatch, isOffline, isLoginValid, isRegisterValid,
  loginUsernameHint, loginPasswordHint, registerLoginHint, registerPasswordHint,
  handleLogin, handleRegister,
} = useAuth()

const tabs: SegmentedOption<AuthSubTab>[] = [
  { value: AUTH_LOGIN_TAB, label: 'Вход' },
  { value: AUTH_REGISTER_TAB, label: 'Регистрация' },
]

const currentTab = computed((): AuthSubTab => (isOffline.value ? AUTH_LOGIN_TAB : props.activeTab))
const isLoginTab = computed((): boolean => currentTab.value === AUTH_LOGIN_TAB)

const formUsername = computed<string>({
  get: (): string => (isLoginTab.value ? loginFormData.value.username : registerFormData.value.login),
  set: (value: string): void => {
    if (isLoginTab.value) loginFormData.value.username = value
    else registerFormData.value.login = value
  },
})

const formPassword = computed<string>({
  get: (): string => (isLoginTab.value ? loginFormData.value.password : registerFormData.value.password),
  set: (value: string): void => {
    if (isLoginTab.value) loginFormData.value.password = value
    else registerFormData.value.password = value
  },
})

const formSubmitLabel = computed((): string => {
  if (isOffline.value) return 'Играть'
  return isLoginTab.value ? 'Войти' : 'Зарегистрироваться'
})

const formIsDisabled = computed((): boolean => (isLoginTab.value ? !isLoginValid.value : !isRegisterValid.value))
const formUsernameLabel = computed((): string => (isLoginTab.value ? 'Никнейм' : 'Логин'))
const formUsernameList = computed((): string[] => (isLoginTab.value ? logins.value : []))
const formUsernameHint = computed((): string => (isLoginTab.value ? loginUsernameHint.value : registerLoginHint.value))
const formPasswordHint = computed((): string => (isLoginTab.value ? loginPasswordHint.value : registerPasswordHint.value))

const switchTab = (tab: AuthSubTab): void => {
  clearError()
  emit('update:activeTab', tab)
}

const handleAuthSubmit = (): void => {
  void (isLoginTab.value ? handleLogin() : handleRegister())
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
      :username-label="formUsernameLabel"
      :username-list="formUsernameList"
      :username-hint="formUsernameHint"
      :password-hint="formPasswordHint"
      @submit="handleAuthSubmit"
      @back="emit('back')"
    >
      <template #tabs>
        <SegmentedControl
          v-if="!isOffline"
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

      <Input
        v-else
        class="auth-tabs__field"
        :model-value="registerFormData.confirmPassword"
        label="Повторите пароль"
        type="password"
        :disabled="isLoading"
        :hint="passwordsMatch ? '' : 'Пароли не совпадают'"
        :invalid="!passwordsMatch"
        @update:model-value="registerFormData.confirmPassword = $event"
      />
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
    margin-top: var(--space-12);
  }
}
</style>
