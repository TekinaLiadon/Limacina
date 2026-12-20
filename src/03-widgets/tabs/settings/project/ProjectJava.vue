<script setup lang="ts">
import { Button } from '@/06-shared'
import { useAlternativeJava } from '@/04-features'
import PathPicker from '../PathPicker.vue'
import SettingsSection from '../SettingsSection.vue'
import SettingsRow from '../SettingsRow.vue'
import AlternativeJavaPopup from '../AlternativeJavaPopup.vue'

const props = defineProps<{
  javaPath: string
  mcVersion: string
}>()

const emit = defineEmits<{
  browse: []
  'java-replaced': []
}>()

const {
  distributions,
  selectedDistribution,
  javaVersion,
  replaceDefault,
  isDownloading,
  isPopupOpen,
  isDistributionsLoading,
  distributionsError,
  versionError,
  downloaded,
  total,
  phase,
  openPopup,
  closePopup,
  cancelDownload,
  startDownload,
} = useAlternativeJava()

const handleOpenPopup = async (): Promise<void> => {
  await openPopup(props.mcVersion)
}

const handleDownload = async (): Promise<void> => {
  const result = await startDownload()
  if (result === 'replaced') emit('java-replaced')
}
</script>

<template>
  <SettingsSection title="Java" storage-key="project-java">
    <PathPicker
      label="Путь к Java"
      :model-value="props.javaPath"
      placeholder="Выберите папку"
      button-label="Выбрать"
      @browse="emit('browse')"
    />

    <SettingsRow label="Другая Java" hint="Сборка только для этого профиля">
      <Button
        class="btn-secondary project-java__download-btn"
        :is-disabled="isDownloading"
        @click="handleOpenPopup"
      >
        Загрузить другую Java
      </Button>
    </SettingsRow>

    <AlternativeJavaPopup
      :visible="isPopupOpen"
      :distributions="distributions"
      :is-downloading="isDownloading"
      :downloaded="downloaded"
      :total="total"
      :phase="phase"
      :is-distributions-loading="isDistributionsLoading"
      :distributions-error="distributionsError"
      :version-error="versionError"
      v-model:selected-distribution="selectedDistribution"
      v-model:replace-default="replaceDefault"
      v-model:version-input="javaVersion"
      @close="closePopup"
      @download="handleDownload"
      @cancel="cancelDownload"
      @retry="handleOpenPopup"
    />
  </SettingsSection>
</template>

<style lang="scss">
.project-java {
  &__download-btn {
    flex-shrink: 0;
    white-space: nowrap;
  }
}

.settings-row__field > .project-java__download-btn {
  flex: 0 0 auto;
  margin-left: auto;
}
</style>
