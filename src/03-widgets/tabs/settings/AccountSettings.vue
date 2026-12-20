<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Button, Input } from '@/06-shared'
import { useAccountSettings, useSettingsNav } from '@/04-features'
import SettingsPageShell from './SettingsPageShell.vue'
import SettingsSection from './SettingsSection.vue'
import SettingsRow from './SettingsRow.vue'

const {
  username,
  oldPassword,
  newPassword,
  confirmPassword,
  passwordsMatch,
  isSamePassword,
  isSubmitDisabled,
  isChanging,
  errorMessage,
  handleChangePassword,
} = useAccountSettings()

const { items } = useSettingsNav()

const accountSection = computed(() => items.value.find((item) => item.key === 'account'))
const isAccountAvailable = computed((): boolean => accountSection.value?.isAvailable ?? false)
const accountReason = computed((): string => accountSection.value?.reason ?? '')
const subtitle = computed((): string => username.value)

const formError = computed((): 'mismatch' | 'same' | '' => {
  if (!passwordsMatch.value) return 'mismatch'
  if (isSamePassword.value) return 'same'
  return ''
})

const serverError = computed((): string => (formError.value === '' ? errorMessage.value : ''))
const justChanged = ref<boolean>(false)

watch([oldPassword, newPassword, confirmPassword], (): void => {
  if (oldPassword.value !== '' || newPassword.value !== '' || confirmPassword.value !== '') {
    justChanged.value = false
  }
})

const showSessions = computed((): boolean =>
  isAccountAvailable.value &&
  formError.value === '' &&
  serverError.value === '' &&
  !isChanging.value &&
  !justChanged.value
)

const handleSubmit = async (): Promise<void> => {
  if (isSubmitDisabled.value) return
  await handleChangePassword()
  if (
    errorMessage.value === '' &&
    oldPassword.value === '' &&
    newPassword.value === '' &&
    confirmPassword.value === ''
  ) {
    justChanged.value = true
  }
}

const newPasswordHint = computed((): string =>
  formError.value === 'same' ? 'Новый пароль совпадает с текущим' : '',
)

const confirmPasswordHint = computed((): string =>
  formError.value === 'mismatch' ? 'Пароли не совпадают' : '',
)
</script>

<template>
  <SettingsPageShell
    title="Аккаунт"
    :subtitle="subtitle"
    :is-loading="false"
    :load-error="''"
    :is-saving="false"
    :is-dirty="false"
  >
    <div class="account-settings">
      <SettingsSection title="Аккаунт">
        <SettingsRow label="Никнейм" hint="Виден другим игрокам на сервере">
          <template #default="{ labelId }">
            <Input
              :model-value="username"
              readonly
              :aria-labelledby="labelId"
            />
          </template>
        </SettingsRow>
      </SettingsSection>

      <form
        v-if="isAccountAvailable"
        class="account-settings__form"
        @submit.prevent="handleSubmit"
      >
        <SettingsSection title="Смена пароля">
          <SettingsRow label="Текущий пароль">
            <template #default="{ labelId }">
              <Input
                v-model="oldPassword"
                type="password"
                placeholder="Текущий пароль"
                :aria-labelledby="labelId"
              />
            </template>
          </SettingsRow>

          <SettingsRow label="Новый пароль" hint="От 8 символов">
            <template #default="{ labelId }">
              <Input
                v-model="newPassword"
                type="password"
                placeholder="Новый пароль"
                :invalid="formError === 'same'"
                :hint="newPasswordHint"
                :aria-labelledby="labelId"
              />
            </template>
          </SettingsRow>

          <SettingsRow label="Повторите новый пароль">
            <template #default="{ labelId }">
              <Input
                v-model="confirmPassword"
                type="password"
                placeholder="Повторите новый пароль"
                :invalid="formError === 'mismatch'"
                :hint="confirmPasswordHint"
                :aria-labelledby="labelId"
              />
            </template>
          </SettingsRow>

          <SettingsRow label="Сменить пароль">
            <div class="account-settings__submit-row">
              <Button
                class="btn-primary account-settings__submit"
                type="submit"
                :is-loading="isChanging"
                :is-disabled="isSubmitDisabled"
              >
                <svg
                  class="btn__icon"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.8"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                >
                  <path
                    d="M6.5 5.5 L17.5 5.5 C18.9 5.5 20 6.6 20 8 L20 15.5 C20 16.9 18.9 18 17.5 18 L6.5 18 C5.1 18 4 16.9 4 15.5 L4 8 C4 6.6 5.1 5.5 6.5 5.5"
                  />
                </svg>
                Сменить пароль
              </Button>
            </div>
          </SettingsRow>
        </SettingsSection>

        <p v-if="serverError" class="account-settings__error">{{ serverError }}</p>
      </form>

      <SettingsSection v-else title="Смена пароля">
        <p class="account-settings__reason">{{ accountReason }}</p>
      </SettingsSection>

      <p v-if="showSessions" class="account-settings__sessions">
        После смены пароля все сессии на других устройствах будут завершены
      </p>
    </div>
  </SettingsPageShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.account-settings {
  display: flex;
  flex-direction: column;
  gap: var(--space-16);

  &__form {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }

  &__error {
    @include mixins.error-box;
  }

  &__submit-row {
    display: flex;
    justify-content: flex-end;
    width: 100%;
  }

  &__submit {
    flex: 0 0 auto;
  }

  &__sessions {
    @include mixins.notice(accent);

    margin: 0;
  }

  &__reason {
    @include mixins.caption-hint(left);
  }
}
</style>
