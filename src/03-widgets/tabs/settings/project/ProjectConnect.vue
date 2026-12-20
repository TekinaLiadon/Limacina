<script setup lang="ts">
import { Button, Input } from '@/06-shared'
import SettingsSection from '../SettingsSection.vue'
import SettingsRow from '../SettingsRow.vue'

defineProps<{
  url: string
  isLoading: boolean
}>()

const emit = defineEmits<{
  get: []
  copy: []
}>()
</script>

<template>
  <SettingsSection title="Подключение к серверу" storage-key="project-connect">
    <SettingsRow label="Адрес для подключения" hint="Выдаёт сервер лаунчера">
      <template #default="{ labelId }">
        <Button
          class="btn-secondary project-connect__get-btn"
          :is-disabled="isLoading"
          :is-loading="isLoading"
          :aria-labelledby="labelId"
          @click="emit('get')"
        >
          Получить url для подключения к серверу
        </Button>
      </template>
    </SettingsRow>

    <SettingsRow
      wide
      label="Ссылка для игроков"
      hint="Отправьте ссылку игрокам, они добавят сервер через Добавить профиль"
    >
      <template #default="{ labelId }">
        <Input
          class="project-connect__url"
          :model-value="url"
          placeholder="Получите ссылку"
          readonly
          :title="url"
          :aria-labelledby="labelId"
        />
        <Button
          class="btn-secondary project-connect__copy-btn"
          :is-disabled="url === ''"
          @click="emit('copy')"
        >
          Скопировать
        </Button>
      </template>
    </SettingsRow>
  </SettingsSection>
</template>

<style lang="scss">
.project-connect {
  &__get-btn,
  &__copy-btn {
    flex-shrink: 0;
    white-space: nowrap;
  }

  &__url {
    .input__text {
      color: var(--login-text-primary);
      cursor: text;
    }
  }
}

.settings-row__field > .project-connect__get-btn {
  flex: 0 0 auto;
  margin-left: auto;
}
</style>
