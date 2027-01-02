<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { Icon, SegmentedControl, type SegmentedOption } from '@/06-shared'
import { useAppearanceSession } from '@/04-features'
import { LoadErrorRow, ModelTab, SkinSettings, SettingsPageShell, SettingsRow, SettingsSection, ThemeModeToggle } from '@/03-widgets'

type AppearanceTab = 'skin' | 'model'

const LOGIN_NOTICE = 'Скин и модель доступны после входа в аккаунт'

const tabs: SegmentedOption<AppearanceTab>[] = [
  { value: 'skin', label: 'Скин' },
  { value: 'model', label: 'Модель' },
]

const route = useRoute()

const {
  isLoading: isSessionLoading,
  isAvailable: isSessionAvailable,
  errorMessage: sessionError,
  retry: retrySession,
} = useAppearanceSession()

const routeName = (): string => (typeof route.name === 'string' ? route.name : '')
const tabFromRoute = (): AppearanceTab => (routeName() === 'SettingsModel' ? 'model' : 'skin')

const activeTab = ref<AppearanceTab>(tabFromRoute())

watch(routeName, (name: string): void => {
  if (name === 'SettingsModel') activeTab.value = 'model'
  if (name === 'SettingsSkin') activeTab.value = 'skin'
})
</script>

<template>
  <SettingsPageShell
    title="Внешний вид"
    subtitle="Тема оформления"
    :is-loading="false"
    :load-error="''"
    :is-saving="false"
    :is-dirty="false"
  >
    <SettingsSection title="Тема оформления">
      <SettingsRow label="Режим">
        <template #default="{ labelId }">
          <div class="appearance-page__mode">
            <ThemeModeToggle variant="labels" :aria-labelledby="labelId" />
          </div>
        </template>
      </SettingsRow>
    </SettingsSection>

    <div class="appearance-page">
      <SegmentedControl
        class="appearance-page__tabs"
        aria-label="Разделы внешнего вида"
        :options="tabs"
        :model-value="activeTab"
        @update:model-value="activeTab = $event"
      />

      <div v-if="isSessionLoading" class="appearance-page__loading" role="status">
        <span>Проверка входа...</span>
      </div>
      <template v-else-if="isSessionAvailable">
        <div v-show="activeTab === 'skin'" class="appearance-page__panel">
          <SkinSettings :active="activeTab === 'skin'" />
        </div>

        <div v-show="activeTab === 'model'" class="appearance-page__panel">
          <ModelTab :active="activeTab === 'model'" />
        </div>
      </template>
      <template v-else>
        <LoadErrorRow
          v-if="sessionError !== ''"
          :message="sessionError"
          :is-loading="isSessionLoading"
          @retry="retrySession"
        />
        <p v-else class="appearance-page__notice">
          <Icon type="lock" class="appearance-page__notice-icon" />
          {{ LOGIN_NOTICE }}
        </p>
      </template>
    </div>
  </SettingsPageShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';
@use '@/01-app/assets/breakpoints';

.appearance-page {
  display: flex;
  flex-direction: column;
  gap: var(--element-gap);

  &__tabs {
    align-self: flex-start;
  }

  &__panel {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__mode {
    display: flex;
    justify-content: flex-end;
    width: 100%;
  }

  &__loading {
    @include mixins.subtle-card(var(--pad-card));
    @include mixins.text(body-sm, muted);

    display: flex;
    align-items: center;
    justify-content: center;
    min-height: var(--control-height-lg);
  }

  &__notice {
    @include mixins.notice(accent);

    gap: var(--space-8);
    margin: 0;
    padding-left: var(--space-12);

    &::before {
      display: none;
    }
  }

  &__notice-icon.icon {
    width: var(--icon-size);
    height: var(--icon-size);
    flex-shrink: 0;
    color: var(--login-text-primary);
  }

  @include breakpoints.media-under-md {
    &__mode {
      justify-content: flex-start;
    }
  }
}
</style>
