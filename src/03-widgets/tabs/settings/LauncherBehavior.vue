<script setup lang="ts">
import { Checkbox, Input } from '@/06-shared'
import SettingsSection from './SettingsSection.vue'
import SettingsRow from './SettingsRow.vue'
import AnimationToggle from './AnimationToggle.vue'
import type { LauncherBehaviorForm } from '@/05-entities'

const props = defineProps<{
  form: LauncherBehaviorForm
  speedLimitError: string
}>()

const emit = defineEmits<{
  'update:form': [value: LauncherBehaviorForm]
}>()

const setField = <K extends keyof LauncherBehaviorForm>(
  key: K,
  value: LauncherBehaviorForm[K],
): void => {
  emit('update:form', { ...props.form, [key]: value })
}

const toSpeedLimit = (value: number | null): number | null => {
  if (value === null) return null
  const parsed = Number(value)
  return Number.isFinite(parsed) ? parsed : null
}

</script>

<template>
  <SettingsSection title="Запуск и закрытие" storage-key="launcher-run">
    <SettingsRow label="Запускать лаунчер при старте системы">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.startWithSystem"
          :aria-labelledby="labelId"
          @update:model-value="setField('startWithSystem', $event)"
        />
      </template>
    </SettingsRow>
    <SettingsRow label="Закрывать лаунчер после запуска игры">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.closeAfterLaunch"
          :aria-labelledby="labelId"
          @update:model-value="setField('closeAfterLaunch', $event)"
        />
      </template>
    </SettingsRow>
    <SettingsRow label="Сворачивать в трей при закрытии">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.minimizeToTray"
          :aria-labelledby="labelId"
          @update:model-value="setField('minimizeToTray', $event)"
        />
      </template>
    </SettingsRow>
  </SettingsSection>

  <SettingsSection title="Уведомления" storage-key="launcher-notifications">
    <SettingsRow label="Системные уведомления при свёрнутом лаунчере">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.systemNotifications"
          :aria-labelledby="labelId"
          @update:model-value="setField('systemNotifications', $event)"
        />
      </template>
    </SettingsRow>
    <SettingsRow label="Показывать статус в Discord">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.discordActivity"
          :aria-labelledby="labelId"
          @update:model-value="setField('discordActivity', $event)"
        />
      </template>
    </SettingsRow>
  </SettingsSection>

  <SettingsSection title="Загрузка и обновление" storage-key="launcher-downloads">
    <SettingsRow label="Ограничение скорости скачивания (КБ/с)">
      <template #default="{ labelId }">
        <Input
          :model-value="form.downloadSpeedLimit"
          placeholder="Без ограничений"
          type="number"
          :invalid="props.speedLimitError !== ''"
          :hint="props.speedLimitError"
          :aria-labelledby="labelId"
          :min="1"
          @update:model-value="setField('downloadSpeedLimit', toSpeedLimit($event))"
        />
      </template>
    </SettingsRow>
    <SettingsRow label="Обновлять лаунчер автоматически">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.autoUpdate"
          :aria-labelledby="labelId"
          @update:model-value="setField('autoUpdate', $event)"
        />
      </template>
    </SettingsRow>
  </SettingsSection>

  <SettingsSection title="Продвинутое" storage-key="launcher-advanced">
    <SettingsRow label="Сохранять старые конфиги Minecraft">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.keepOldConfigs"
          :aria-labelledby="labelId"
          @update:model-value="setField('keepOldConfigs', $event)"
        />
      </template>
    </SettingsRow>
    <SettingsRow label="Показывать страницу отладки">
      <template #default="{ labelId }">
        <Checkbox
          class="launcher-behavior__switch"
          :model-value="form.debugMode"
          :aria-labelledby="labelId"
          @update:model-value="setField('debugMode', $event)"
        />
      </template>
    </SettingsRow>
    <SettingsRow label="Анимации интерфейса">
      <template #default="{ labelId }">
        <AnimationToggle class="launcher-behavior__switch" :aria-labelledby="labelId" />
      </template>
    </SettingsRow>
  </SettingsSection>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.launcher-behavior {
  &__switch {
    width: 100%;
    justify-content: flex-end;

    @include breakpoints.media-under-sm {
      justify-content: flex-start;
    }
  }
}
</style>
