<script setup lang="ts">
import { computed } from 'vue'
import { Button, Dropdown, Skeleton, type DropdownOption } from '@/06-shared'
import { useLauncherUpdate } from '@/04-features'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import SettingsRow from './SettingsRow.vue'

const {
  versions,
  selectedVersion,
  currentVersion,
  isLoading,
  loadError,
  isApplying,
  isApplyDisabled,
  selectVersion,
  handleApplyVersion,
  retryLoad,
} = useLauncherUpdate()

const versionOptions = computed((): DropdownOption[] =>
  versions.value.map((entry): DropdownOption => ({
    value: entry.version,
    title: entry.version === currentVersion.value ? `${entry.version} (текущая)` : entry.version,
  }))
)

const availableVersion = computed((): string => {
  const [newest] = versions.value
  if (!newest || newest.version === currentVersion.value) return ''
  return newest.version
})

const versionHint = computed((): string =>
  availableVersion.value
    ? `Установлена v${currentVersion.value}, доступна v${availableVersion.value}`
    : `Установлена v${currentVersion.value}`
)
</script>

<template>
  <div class="launcher-update">
    <SettingsRow label="Версия лаунчера" :hint="versionHint">
      <template #default="{ labelId }">
        <Dropdown
          v-if="versions.length > 0"
          class="launcher-update__select"
          :options="versionOptions"
          :model-value="selectedVersion"
          :disabled="isLoading || isApplying"
          :open-up="true"
          :aria-labelledby="labelId"
          width="var(--launcher-update-select-width)"
          @update:model-value="selectVersion"
        />
        <Skeleton
          v-else-if="isLoading"
          class="launcher-update__skeleton"
          variant="line"
          height="var(--control-height)"
          aria-hidden="true"
        />
        <span v-else-if="!loadError" class="launcher-update__empty">
          Доступные версии лаунчера не найдены
        </span>
        <Button
          class="btn-secondary launcher-update__apply"
          :is-loading="isApplying"
          :is-disabled="isApplyDisabled"
          @click="handleApplyVersion"
        >
          Установить
        </Button>
      </template>
    </SettingsRow>

    <LoadErrorRow :message="loadError" :is-loading="isLoading" @retry="retryLoad" />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.launcher-update {
  --launcher-update-select-width: 190px;

  .settings-row__field > &__select,
  .settings-row__field > &__skeleton {
    flex: 0 0 var(--launcher-update-select-width);
  }

  &__apply {
    white-space: nowrap;
    flex-shrink: 0;
  }

  &__empty {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
    text-align: left;
    overflow-wrap: anywhere;
  }

  @include breakpoints.media-under-sm {
    .settings-row__field > &__select,
    .settings-row__field > &__skeleton {
      flex: 1 1 auto;
    }
  }
}
</style>
