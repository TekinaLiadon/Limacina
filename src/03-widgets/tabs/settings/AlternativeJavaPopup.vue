<script setup lang="ts">
import { computed } from 'vue'
import {
  Button,
  Checkbox,
  Dropdown,
  Input,
  PopupShell,
  ProgressBar,
  Skeleton,
  type JavaDistribution,
} from '@/06-shared'

import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import { alternativeJavaModelDefaults, useAlternativeJavaModels, type AlternativeJavaModelProps } from './alternativeJavaModels'

const BYTES_PER_MB = 1024 * 1024

const props = withDefaults(defineProps<{
  visible: boolean
  distributions: JavaDistribution[]
  isDownloading: boolean
  downloaded?: number
  total?: number
  phase?: 'download' | 'extract'
  isDistributionsLoading: boolean
  distributionsError: string
  versionError: string
} & AlternativeJavaModelProps>(), { ...alternativeJavaModelDefaults, downloaded: 0, total: 0, phase: 'download' })

const emit = defineEmits<{
  close: []
  download: []
  cancel: []
  retry: []
  'update:selectedDistribution': [string]
  'update:replaceDefault': [boolean]
  'update:versionInput': [string]
}>()

const { selectedDistribution, replaceDefault, versionInput } = useAlternativeJavaModels(props)

const dropdownOptions = computed((): { title: string; value: string }[] =>
  props.distributions.map((d) => ({ title: d.name, value: d.name })),
)

const downloadProgress = computed((): number => {
  if (props.total <= 0) return 0
  return (props.downloaded / props.total) * 100
})

const isExtractPhase = computed((): boolean => props.phase === 'extract')

const progressValue = computed((): number => (isExtractPhase.value ? 100 : downloadProgress.value))

const formatMegabytes = (bytes: number): string => {
  const value = (bytes / BYTES_PER_MB).toFixed(1)
  return value.endsWith('.0') ? value.slice(0, -2) : value
}

const downloadedLabel = computed((): string => {
  const base = `Скачано: ${formatMegabytes(props.downloaded)} МБ`
  return props.total > 0 ? `${base} из ${formatMegabytes(props.total)} МБ` : base
})
</script>

<template>
  <PopupShell :visible="visible" title="Загрузка Java" panel-class="alt-java-popup" @close="emit('close')">
    <template v-if="!isDownloading">
      <div class="alt-java-popup__form">
        <div class="alt-java-popup__field">
          <span class="alt-java-popup__label">Вендор</span>
          <Dropdown
            v-if="distributions.length > 0"
            v-model="selectedDistribution"
            :options="dropdownOptions"
            width="100%"
          />
          <Skeleton
            v-else-if="isDistributionsLoading"
            variant="line"
            height="var(--control-height)"
            aria-hidden="true"
          />
          <LoadErrorRow
            v-else-if="distributionsError"
            :message="distributionsError"
            :is-loading="isDistributionsLoading"
            @retry="emit('retry')"
          />
          <span v-else class="alt-java-popup__empty">
            Доступные дистрибутивы не найдены
          </span>
        </div>
        <div class="alt-java-popup__field">
          <span class="alt-java-popup__label">Версия Java</span>
          <Input
            v-model="versionInput"
            placeholder="Авто (на основе MC)"
            hint="Пусто значит авто по версии Minecraft"
          />
          <span v-if="versionError" class="alt-java-popup__version-error">
            {{ versionError }}, будет использована версия по умолчанию
          </span>
        </div>
        <Checkbox
          v-model="replaceDefault"
          label="Заменить Java по умолчанию"
        />
        <div class="alt-java-popup__actions">
          <Button
            class="btn-primary alt-java-popup__btn"
            :is-disabled="distributions.length === 0 || selectedDistribution === ''"
            @click="emit('download')"
          >
            Загрузить
          </Button>
          <Button
            v-focus
            class="btn-quiet alt-java-popup__btn"
            @click="emit('close')"
          >
            Отмена
          </Button>
        </div>
      </div>
    </template>
    <template v-else>
      <div class="alt-java-popup__loading">
        <template v-if="selectedDistribution">
          <span class="alt-java-popup__dist">{{ selectedDistribution }}</span>
          <span v-if="versionInput" class="alt-java-popup__version">Java {{ versionInput }}</span>
        </template>
        <ProgressBar
          :progress="progressValue"
          :show-label="!isExtractPhase"
          aria-label="Прогресс загрузки Java"
        />
        <template v-if="isExtractPhase">
          <span class="alt-java-popup__phase">Распаковка…</span>
          <span class="alt-java-popup__extract-hint">
            Извлечение файлов в папку Java
          </span>
        </template>
        <span v-else class="alt-java-popup__downloaded">{{ downloadedLabel }}</span>
        <div class="alt-java-popup__actions">
          <Button
            v-focus
            class="btn-quiet alt-java-popup__btn"
            @click="emit('cancel')"
          >
            Отмена
          </Button>
        </div>
      </div>
    </template>
  </PopupShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.alt-java-popup {
  --alt-java-popup-width: 440px;
  --alt-java-popup-height: 336px;

  @include mixins.popup-card(var(--alt-java-popup-width));

  display: flex;
  flex-direction: column;
  gap: var(--space-20);
  max-height: var(--alt-java-popup-height);
  overflow-y: auto;

  &__form {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    text-align: left;
  }

  &__label {
    font-size: var(--text-button);
    line-height: var(--leading-button);
    font-weight: var(--weight-medium);
    color: var(--login-text-secondary);
  }

  &__dist {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
    text-align: left;
  }

  &__version {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
    text-align: left;
  }

  &__extract-hint {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
    text-align: left;
  }

  &__empty {
    font-size: var(--text-body-sm);
    color: var(--login-text-muted);
  }

  &__version-error {
    font-size: var(--text-caption);
    color: var(--error);
    text-align: left;
    overflow-wrap: anywhere;
  }

  @include mixins.popup-actions('&__btn');

  &__loading {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  &__phase {
    font-size: var(--text-body-sm);
    color: var(--login-text-muted);
    text-align: left;
  }

  &__downloaded {
    font-size: var(--text-caption);
    color: var(--login-text-secondary);
    font-variant-numeric: tabular-nums;
    text-align: left;
  }
}
</style>
