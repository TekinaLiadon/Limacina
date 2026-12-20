<script setup lang="ts">
import { computed, ref } from 'vue'
import { Button, Icon, SegmentedControl, type SegmentedOption } from '@/06-shared'
import { useCoreStore } from '@/05-entities'
import { useGameOptions } from '@/04-features'
import SettingsPageShell from './SettingsPageShell.vue'
import SettingsSection from './SettingsSection.vue'
import GameOptionsFields from './game/GameOptionsFields.vue'
import ResourcePacksOptions from './game/ResourcePacksOptions.vue'
import GameOptionsSkeleton from './game/GameOptionsSkeleton.vue'
import { chatOptionFields, graphicsOptionFields, soundOptionFields } from './game/options'

type GameGroupKey = 'graphics' | 'sound' | 'chat' | 'packs'

const gameGroups: SegmentedOption<GameGroupKey>[] = [
  { value: 'graphics', label: 'Графика' },
  { value: 'sound', label: 'Звук' },
  { value: 'chat', label: 'Чат' },
  { value: 'packs', label: 'Ресурспаки' },
]

const activeGroup = ref<GameGroupKey>('graphics')
const coreStore = useCoreStore()

const subtitle = computed((): string => {
  const project = coreStore.currentProject
  return project ? `Настройки options.txt профиля ${project}` : 'Настройки options.txt'
})

const graphicsFields = graphicsOptionFields.filter((field) => field.kind !== 'checkbox')
const screenFields = graphicsOptionFields.filter((field) => field.kind === 'checkbox')

const {
  options,
  isLoading,
  loadError,
  isSaving,
  isSavingGlobal,
  isDirty,
  hasGlobal,
  versionReady,
  availableResourcePacks,
  handleImportGlobal,
  handleSave,
  handleSaveGlobal,
  retryLoad,
} = useGameOptions()

const isNotInstalled = computed((): boolean =>
  !versionReady.value && !isLoading.value && loadError.value === '',
)

const isGlobalSaveDisabled = computed((): boolean =>
  isSaving.value || isSavingGlobal.value || isLoading.value || loadError.value !== '',
)

const isImportDisabled = computed((): boolean => isLoading.value || loadError.value !== '')
</script>

<template>
  <SettingsPageShell
    title="Игра"
    :subtitle="subtitle"
    :is-loading="isLoading"
    :load-error="loadError"
    :is-saving="isSaving"
    :is-dirty="isDirty"
    @retry="retryLoad"
    @save="handleSave"
  >
    <template #actions>
      <Button
        class="btn-secondary btn-sm game-settings__save-global"
        :is-loading="isSavingGlobal || isLoading"
        :is-disabled="isGlobalSaveDisabled"
        @click="handleSaveGlobal"
      >
        Сохранить глобально
      </Button>
      <Button
        v-if="hasGlobal"
        class="btn-secondary btn-sm game-settings__import-btn"
        :is-disabled="isImportDisabled"
        @click="handleImportGlobal"
      >
        <Icon type="upload" class="btn__icon" />
        Импортировать общие
      </Button>
    </template>

    <template #head>
      <p v-if="isNotInstalled" class="game-settings__not-installed">
        Игра ещё не установлена: настройки запомнятся в лаунчере и впишутся в
        options.txt при установке
      </p>

      <SegmentedControl
        class="game-settings__segment"
        aria-label="Группа настроек игры"
        :options="gameGroups"
        :model-value="activeGroup"
        @update:model-value="activeGroup = $event"
      />
    </template>

    <template #loading>
      <SettingsSection title="Графика" storage-key="game-graphics">
        <GameOptionsSkeleton :lines="5" />
      </SettingsSection>
      <SettingsSection title="Экран" storage-key="game-screen">
        <GameOptionsSkeleton :lines="4" />
      </SettingsSection>
      <SettingsSection v-if="activeGroup === 'packs'" title="Ресурспаки" storage-key="game-packs">
        <GameOptionsSkeleton :lines="5" />
      </SettingsSection>
    </template>

    <template v-if="activeGroup === 'graphics'">
      <SettingsSection title="Графика" storage-key="game-graphics">
        <GameOptionsFields
          :fields="graphicsFields"
          :options="options"
          @update:options="options = $event"
        />
      </SettingsSection>
      <SettingsSection title="Экран" storage-key="game-screen">
        <GameOptionsFields
          :fields="screenFields"
          :options="options"
          @update:options="options = $event"
        />
      </SettingsSection>
    </template>

    <SettingsSection v-else-if="activeGroup === 'sound'" title="Звук" storage-key="game-sound">
      <GameOptionsFields
        :fields="soundOptionFields"
        :options="options"
        @update:options="options = $event"
      />
    </SettingsSection>

    <SettingsSection v-else-if="activeGroup === 'chat'" title="Чат" storage-key="game-chat">
      <GameOptionsFields
        :fields="chatOptionFields"
        :options="options"
        @update:options="options = $event"
      />
    </SettingsSection>

    <SettingsSection v-else title="Ресурспаки" storage-key="game-packs">
      <ResourcePacksOptions
        :options="options"
        :available-packs="availableResourcePacks"
        :is-loading="isLoading"
        @update:options="options = $event"
      />
    </SettingsSection>
  </SettingsPageShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.game-settings {
  &__segment {
    align-self: flex-start;
  }

  &__not-installed {
    @include mixins.notice(accent);

    margin: 0;
    padding-block: var(--space-12);
  }
}
</style>
