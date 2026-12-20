<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { SegmentedControl, type SegmentedOption, type ProjectConfig } from '@/06-shared'
import { useAddProfile, useOfflineProfileForm } from '@/04-features'
import ServerProfileForm from '@/03-widgets/tabs/profile/ServerProfileForm.vue'
import OfflineProfileForm from '@/03-widgets/tabs/profile/OfflineProfileForm.vue'
import type { ProfileKind } from '@/05-entities'

const props = defineProps<{
  embedded?: boolean
}>()

const router = useRouter()

const {
  isSubmitting,
  errorMessage,
  serverForm,
  isServerValid,
  submitServer,
} = useAddProfile()

const {
  kind,
  offlineForm,
  mcVersionOptions,
  loaderOptions,
  loaderVersionOptions,
  needsLoaderVersion,
  isLoadingMcVersions,
  isLoadingLoaderVersions,
  mcVersionsError,
  loaderVersionsError,
  isOfflineValid,
  selectKind,
  submitOffline,
} = useOfflineProfileForm({ isSubmitting, errorMessage })

const kindTabs: SegmentedOption<ProfileKind>[] = [
  { value: 'server', label: 'Сервер' },
  { value: 'offline', label: 'Одиночная игра' },
]

const handleKindSelect = (nextKind: ProfileKind): void => {
  void selectKind(nextKind)
}

const isEmbedded = computed((): boolean => props.embedded ?? false)

const canGoBack = computed((): boolean => !isEmbedded.value)

const goToAccounts = (config: ProjectConfig | null): void => {
  if (config) router.push({ name: 'Accounts' })
}

const handleBack = (): void => {
  router.push({ name: 'Accounts' })
}

const handleServerSubmit = async (): Promise<void> => {
  goToAccounts(await submitServer())
}

const handleOfflineSubmit = async (): Promise<void> => {
  goToAccounts(await submitOffline())
}
</script>

<template>
  <div class="add-profile-tab" :class="{ 'add-profile-tab--embedded': isEmbedded }">
    <header class="add-profile-tab__header">
      <span v-if="isEmbedded" class="add-profile-tab__eyebrow eyebrow">Первый запуск</span>
      <h1 v-if="isEmbedded" class="add-profile-tab__title">Добавить профиль</h1>
      <h2 v-else class="add-profile-tab__title">Добавить профиль</h2>
    </header>

    <SegmentedControl
      class="add-profile-tab__switch"
      semantics="tabs"
      aria-label="Тип профиля"
      panel-id="add-profile-kind-panel"
      id-prefix="add-profile-kind"
      :options="kindTabs"
      :model-value="kind"
      @update:model-value="handleKindSelect"
    />

    <div
      id="add-profile-kind-panel"
      role="tabpanel"
      class="add-profile-tab__form"
      :aria-labelledby="`add-profile-kind-${kind}`"
    >
      <ServerProfileForm
        v-if="kind === 'server'"
        :form="serverForm"
        :is-submitting="isSubmitting"
        :is-valid="isServerValid"
        :error-message="errorMessage"
        :can-go-back="canGoBack"
        @update:form="serverForm = $event"
        @submit="handleServerSubmit"
        @back="handleBack"
      />

      <OfflineProfileForm
        v-else
        :form="offlineForm"
        :mc-version-options="mcVersionOptions"
        :loader-options="loaderOptions"
        :loader-version-options="loaderVersionOptions"
        :needs-loader-version="needsLoaderVersion"
        :is-loading-mc-versions="isLoadingMcVersions"
        :is-loading-loader-versions="isLoadingLoaderVersions"
        :mc-versions-error="mcVersionsError"
        :loader-versions-error="loaderVersionsError"
        :is-submitting="isSubmitting"
        :is-valid="isOfflineValid"
        :error-message="errorMessage"
        :can-go-back="canGoBack"
        @update:form="offlineForm = $event"
        @submit="handleOfflineSubmit"
        @back="handleBack"
      />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.add-profile-tab {
  @include mixins.page-scaffold(none);

  text-align: left;

  &__header {
    display: flex;
    flex-direction: column;
  }

  &__eyebrow {
    display: block;
    margin-bottom: var(--space-12);
  }

  &__title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    color: var(--login-text-primary);
  }

  &__switch {
    align-self: flex-start;
    max-width: 100%;
    margin-top: var(--space-8);
  }

  &__form {
    width: 100%;
    margin-top: var(--space-16);
  }

  &--embedded {
    max-width: none;
    margin: 0;
    padding: 0;
    height: auto;

    .add-profile-tab__switch {
      margin-top: var(--space-12);
    }
  }
}
</style>
