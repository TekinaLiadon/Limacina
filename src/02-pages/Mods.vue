<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { EmptyState, ModrinthCatalogList, ModrinthInstalled, ModrinthModsetPopup, ModrinthPagination, ModrinthProjectPopup, ModrinthSearch, ModrinthViews } from '@/03-widgets'
import { useModrinth, useModrinthModset } from '@/04-features'
import { useCoreStore, useNotificationStore } from '@/05-entities'
import {
  Button,
  Icon,
  type ModrinthInstalledMod,
  type ModrinthSearchHit,
} from '@/06-shared'
import type { ModsView } from '@/03-widgets/types'

const coreStore = useCoreStore()
const notificationStore = useNotificationStore()

const {
  query,
  sort,
  categories,
  hits,
  total,
  totalPages,
  currentPage,
  versionNumbers,
  searchVersionsFailed,
  isSearching,
  searchError,
  installed,
  isLoadingInstalled,
  installedIds,
  updates,
  isCheckingUpdates,
  installingId,
  isOpeningFolder,
  actionError,
  installedError,
  activeHit,
  isPopupVisible,
  popupDetails,
  isPopupLoading,
  popupError,
  search,
  loadPage,
  loadInstalled,
  checkForUpdates,
  install,
  uninstall,
  openFolder,
  openDetails,
  closeDetails,
} = useModrinth()

const {
  isPopupVisible: isModsetPopupVisible,
  view: modsetView,
  exportReport: modsetExportReport,
  importPreview: modsetImportPreview,
  importReport: modsetImportReport,
  isExporting,
  isConfirming: isModsetBusy,
  removeMissing: modsetRemoveMissing,
  extraMods: modsetExtraMods,
  actionError: modsetError,
  openExport,
  openImport,
  confirmPopup: confirmModset,
  closePopup: closeModset,
} = useModrinthModset(
  (): Promise<void> => loadInstalled(),
  (): ModrinthInstalledMod[] => installed.value,
)

const activeView = ref<ModsView>('catalog')

const isServerView = computed((): boolean => !coreStore.isOfflineProject)

const hintText = computed((): string => {
  if (isServerView.value) return 'Моды серверного профиля приходят с сервера при запуске.'
  const mcVersion = coreStore.projectConfig?.mcVersion ?? ''
  const versionPart = mcVersion ? ` (Minecraft ${mcVersion})` : ''
  return `Моды Modrinth для одиночного профиля${versionPart}. Требуемые зависимости устанавливаются автоматически.`
})

const updatesCount = computed((): number => Object.keys(updates.value).length)

const popupIsInstalled = computed((): boolean => {
  const hit = activeHit.value
  return hit !== null && installedIds.value.has(hit.project_id)
})

const popupUpdateVersion = computed((): string => {
  const hit = activeHit.value
  return hit !== null ? (updates.value[hit.project_id] ?? '') : ''
})

const popupIsBusy = computed((): boolean => {
  const hit = activeHit.value
  return hit !== null && installingId.value === hit.project_id
})

const popupIsBusyAny = computed((): boolean => installingId.value !== null)

const popupInstallingVersionId = ref<string | null>(null)

const handleInstall = async (hit: ModrinthSearchHit): Promise<void> => {
  await install(hit.project_id)
}

const handleUpdate = async (projectId: string): Promise<void> => {
  await install(projectId)
}

const handleUninstall = async (projectId: string): Promise<void> => {
  const confirmed = await notificationStore.confirm('Удалить этот мод из профиля?', { tone: 'danger' })
  if (!confirmed) return
  await uninstall(projectId)
}

const handlePopupInstall = async (): Promise<void> => {
  const hit = activeHit.value
  if (hit === null) return
  await handleInstall(hit)
}

const handlePopupUpdate = async (): Promise<void> => {
  const hit = activeHit.value
  if (hit === null) return
  await handleUpdate(hit.project_id)
}

const handlePopupRetry = (): void => {
  const hit = activeHit.value
  if (hit === null) return
  openDetails(hit)
}

const handlePopupInstallVersion = async (versionId: string): Promise<void> => {
  const hit = activeHit.value
  if (hit === null) return
  popupInstallingVersionId.value = versionId
  await install(hit.project_id, versionId)
  popupInstallingVersionId.value = null
}

onMounted((): void => {
  if (isServerView.value) return
  void loadInstalled()
  void search(0)
})
</script>

<template>
  <div class="mods-page">
    <header class="mods-page__header">
      <div class="mods-page__title-row">
        <h2 class="mods-page__title">Моды</h2>
        <Button
          class="btn-secondary btn-sm mods-page__folder"
          :is-loading="isOpeningFolder"
          @click="openFolder"
        >
          <Icon type="folder" class="btn__icon" />
          Открыть папку модов
        </Button>
      </div>
      <p class="mods-page__hint">{{ hintText }}</p>
    </header>

    <p v-if="isServerView && actionError !== ''" class="mods-page__error" role="alert">
      {{ actionError }}
    </p>

    <EmptyState
      v-if="isServerView"
      title="Моды серверного профиля"
      text="Список модов приходит с сервера при запуске. Каталог Modrinth для серверного профиля пока недоступен"
    >
      <template #icon>
        <Icon type="puzzle" />
      </template>
    </EmptyState>

    <template v-else>
      <ModrinthViews
        :active-view="activeView"
        :installed-count="installed.length"
        :updates-count="updatesCount"
        @update:active-view="activeView = $event"
      />

      <section
        id="modrinth-view-panel"
        role="tabpanel"
        :aria-labelledby="`modrinth-view-${activeView}`"
        class="mods-page__section"
      >
        <template v-if="activeView === 'catalog'">
          <ModrinthSearch
            :query="query"
            :sort="sort"
            :categories="categories"
            :is-searching="isSearching"
            @update:query="query = $event"
            @update:sort="sort = $event"
            @update:categories="categories = $event"
            @search="loadPage(1)"
          />

          <ModrinthCatalogList
            :hits="hits"
            :total="total"
            :version-numbers="versionNumbers"
            :search-versions-failed="searchVersionsFailed"
            :is-searching="isSearching"
              :search-error="searchError"
              :action-error="actionError"
              :installed-error="installedError"
              :is-loading-installed="isLoadingInstalled"
              :installed-ids="installedIds"
              :updates="updates"
              :installing-id="installingId"
              @install="handleInstall"
              @update="handleUpdate"
              @details="openDetails"
              @retry-search="loadPage(currentPage)"
              @retry-installed="loadInstalled"
            />

          <ModrinthPagination
            v-if="totalPages > 1 && hits.length > 0"
            :current-page="currentPage"
            :total-pages="totalPages"
            :is-searching="isSearching"
            @select="loadPage"
          />
        </template>

        <ModrinthInstalled
          v-else
          :mods="installed"
          :updates="updates"
          :installing-id="installingId"
          :is-loading="isLoadingInstalled"
          :is-checking-updates="isCheckingUpdates"
          :is-exporting="isExporting"
          :action-error="actionError"
          :installed-error="installedError"
          @check-updates="checkForUpdates"
          @export-modset="openExport"
          @import-modset="openImport"
          @retry-installed="loadInstalled"
          @open-catalog="activeView = 'catalog'"
          @update="handleUpdate"
          @uninstall="handleUninstall"
        />
      </section>

      <ModrinthModsetPopup
        :visible="isModsetPopupVisible"
        :view="modsetView"
        :export-report="modsetExportReport"
        :import-preview="modsetImportPreview"
        :import-report="modsetImportReport"
        :installed-ids="installedIds"
        :extra-mods="modsetExtraMods"
        :remove-missing="modsetRemoveMissing"
        :is-busy="isModsetBusy"
        :action-error="modsetError"
        @update:remove-missing="modsetRemoveMissing = $event"
        @confirm="confirmModset"
        @close="closeModset"
      />

      <ModrinthProjectPopup
        :visible="isPopupVisible"
        :hit="activeHit"
        :details="popupDetails"
        :is-loading="isPopupLoading"
        :load-error="popupError"
        :is-installed="popupIsInstalled"
        :update-version="popupUpdateVersion"
        :is-busy="popupIsBusy"
        :is-busy-any="popupIsBusyAny"
        :installing-version-id="popupInstallingVersionId"
        :action-error="actionError"
        @install="handlePopupInstall"
        @update="handlePopupUpdate"
        @install-version="handlePopupInstallVersion"
        @retry="handlePopupRetry"
        @close="closeDetails"
      />
    </template>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';
@use '@/01-app/assets/mixins';

.mods-page {
  @include mixins.page-scaffold(none);

  position: relative;
  gap: var(--element-gap);
  text-align: left;

  &__header {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  &__title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);

    @include breakpoints.media-under-sm {
      flex-wrap: wrap;
    }
  }

  &__title {
    @include mixins.title-typography;
  }

  &__folder {
    flex-shrink: 0;
  }

  &__hint {
    @include mixins.text(body-sm, muted, left);
  }

  &__error {
    @include mixins.notice(error);
  }

  &__section {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }
}
</style>
