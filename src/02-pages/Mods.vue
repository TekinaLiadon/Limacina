<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ModrinthCatalogList, ModrinthInstalled, ModrinthModsetPopup, ModrinthPagination, ModrinthProjectPopup, ModrinthSearch, ModrinthViews } from '@/03-widgets'
import { useModrinth, useModrinthModset } from '@/04-features'
import { useCoreStore, useNotificationStore } from '@/05-entities'
import type {
  ModrinthInstalledMod,
  ModrinthSearchHit,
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
      <h2 class="mods-page__title">Моды</h2>
      <p class="mods-page__hint">{{ hintText }}</p>
    </header>

    <div v-if="isServerView" class="mods-page__server">
      <span class="mods-page__server-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <rect x="4" y="4.5" width="16" height="6" rx="2" />
          <rect x="4" y="13.5" width="16" height="6" rx="2" />
          <path d="M8 7.5H8.01" />
          <path d="M8 16.5H8.01" />
          <path d="M12 7.5H16" />
          <path d="M12 16.5H16" />
        </svg>
      </span>
      <h3 class="mods-page__server-title">Моды серверного профиля</h3>
      <p class="mods-page__server-text">
        Список модов приходит с сервера при запуске. Каталог Modrinth для серверного профиля пока недоступен
      </p>
    </div>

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
            :installed-ids="installedIds"
            :updates="updates"
            :installing-id="installingId"
            @install="handleInstall"
            @update="handleUpdate"
            @details="openDetails"
            @retry-search="loadPage(currentPage)"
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
          :is-opening-folder="isOpeningFolder"
          :is-checking-updates="isCheckingUpdates"
          :is-exporting="isExporting"
          :action-error="actionError"
          :installed-error="installedError"
          @open-folder="openFolder"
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

  &__title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__hint {
    @include mixins.caption-hint(left);

    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
  }

  &__section {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
  }

  &__server {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-48) var(--space-16);
    text-align: center;
  }

  &__server-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--space-48) * 2);
    height: calc(var(--space-48) * 2);
    margin-bottom: var(--space-12);
    border-radius: var(--radius-card-lg);
    background: var(--surface-light);
    color: var(--login-text-secondary);

    svg {
      width: var(--space-48);
      height: var(--space-48);
    }
  }

  &__server-title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__server-text {
    max-width: var(--settings-row-width);
    margin: 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--login-text-muted);
  }
}
</style>
