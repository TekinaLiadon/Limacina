<script setup lang="ts">
import { computed } from 'vue'
import SettingsSection from '../SettingsSection.vue'
import SettingsRow from '../SettingsRow.vue'
import DangerActionButton from '../DangerActionButton.vue'

const props = withDefaults(defineProps<{
  canDelete: boolean
  isClearing: boolean
  isDeleting: boolean
  projectName?: string
}>(), {
  projectName: '',
})

const emit = defineEmits<{
  'clear-config': []
  'delete-project': []
}>()

const deleteHint = computed((): string =>
  props.projectName === ''
    ? 'Профиль и его файлы будут удалены с диска'
    : `Профиль ${props.projectName} и его файлы будут удалены с диска`
)
</script>

<template>
  <SettingsSection title="Опасная зона" storage-key="project-danger" variant="danger">
    <SettingsRow
      label="Конфиги игры"
      hint="Настройки управления и графики вернутся к значениям по умолчанию"
    >
      <DangerActionButton
        class="project-danger__clear"
        label="Очистить конфиги игры"
        :is-loading="isClearing"
        @action="emit('clear-config')"
      />
    </SettingsRow>

    <SettingsRow v-if="canDelete" label="Удаление проекта" :hint="deleteHint">
      <DangerActionButton
        class="project-danger__button"
        label="Удалить проект"
        :is-loading="isDeleting"
        @action="emit('delete-project')"
      />
    </SettingsRow>
  </SettingsSection>
</template>

<style lang="scss">
.project-danger {
  &__clear,
  &__button {
    flex: 0 0 auto;
    margin-left: auto;
    white-space: nowrap;
  }
}

.settings-row__field > .project-danger__clear,
.settings-row__field > .project-danger__button {
  flex: 0 0 auto;
  margin-left: auto;
}
</style>
