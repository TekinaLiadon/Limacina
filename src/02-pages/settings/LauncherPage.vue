<script setup lang="ts">
import { computed } from 'vue'
import { useLauncherSettings } from '@/04-features'
import { PathPicker, LauncherUpdate, LauncherBehavior, SettingsSection, SettingsPageShell } from '@/03-widgets'
import { useCoreStore } from '@/05-entities'

const coreStore = useCoreStore()

const {
  behaviorForm,
  launcherPath,
  downloadSpeedLimitError,
  isLoading,
  loadError,
  isSaving,
  isDirty,
  selectLauncherFolder,
  handleSave,
  retryLoad,
} = useLauncherSettings()

const canSave = computed((): boolean => isDirty.value && !isLoading.value && loadError.value === '')
</script>

<template>
  <SettingsPageShell
    title="Лаунчер"
    subtitle="Папка установки, поведение окна, загрузка и обновление"
    :is-loading="isLoading"
    :load-error="loadError"
    :is-saving="isSaving"
    :is-dirty="canSave"
    @retry="retryLoad"
    @save="handleSave"
  >
    <SettingsSection title="Расположение" storage-key="launcher-location">
      <PathPicker
        label="Путь к лаунчеру"
        placeholder="Путь не установлен"
        hint="Профили, моды и настройки хранятся в этой папке"
        :model-value="launcherPath"
        @browse="selectLauncherFolder"
      />
    </SettingsSection>

    <LauncherBehavior v-model:form="behaviorForm" :speed-limit-error="downloadSpeedLimitError" />

    <SettingsSection
      v-if="coreStore.isServerBuild"
      title="Обновление лаунчера"
      storage-key="launcher-update"
    >
      <LauncherUpdate />
    </SettingsSection>
  </SettingsPageShell>
</template>
