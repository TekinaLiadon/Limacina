<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  Button,
  MarkdownText,
  PopupShell,
  Preloader,
  getErrorMessage,
  openExternalUrl,
  formatCount,
  formatDate,
  type ModLoaderKind,
  type ModrinthProjectDetails,
  type ModrinthSearchHit,
  type ModrinthSide,
  type ModrinthVersion,
  type ModrinthVersionType,
} from '@/06-shared'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import ModrinthIcon from './ModrinthIcon.vue'
import ModrinthInstallActions from './ModrinthInstallActions.vue'
import { MODRINTH_BASE_URL, MODRINTH_CATEGORY_LABELS, MODRINTH_DOWNLOAD_FORMS, MODRINTH_FOLLOW_FORMS } from '@/04-features'
import { LOADER_LABELS, useNotificationStore } from '@/05-entities'

const props = defineProps<{
  visible: boolean
  hit: ModrinthSearchHit | null
  details: ModrinthProjectDetails | null
  isLoading: boolean
  loadError: string
  isInstalled: boolean
  updateVersion: string
  isBusy: boolean
  isBusyAny: boolean
  actionError: string
  installingVersionId: string | null
}>()

const emit = defineEmits<{
  close: []
  install: []
  update: []
  'install-version': [versionId: string]
  retry: []
}>()

const notification = useNotificationStore()

const VERSIONS_STEP = 20

const expandedChangelogs = ref<Set<string>>(new Set())
const visibleVersionsLimit = ref<number>(VERSIONS_STEP)

const visibleVersions = computed((): ModrinthVersion[] =>
  props.details?.versions.slice(0, visibleVersionsLimit.value) ?? [])

const hiddenVersionsCount = computed((): number =>
  (props.details?.versions.length ?? 0) - visibleVersions.value.length)

function showMoreVersions(): void {
  visibleVersionsLimit.value += VERSIONS_STEP
}

const sideLabels: Record<ModrinthSide, string> = {
  required: 'обязателен',
  optional: 'опционален',
  unsupported: 'не поддерживается',
}

const versionTypeLabels: Record<ModrinthVersionType, string> = {
  release: 'релиз',
  beta: 'бета',
  alpha: 'альфа',
}

const titleText = computed((): string => props.hit?.title ?? props.details?.project.title ?? '?')

const authorText = computed((): string => {
  const author = props.hit?.author
  return author === null || author === undefined ? '' : author
})

const statText = computed((): string => {
  const { hit } = props
  if (hit === null) return ''
  return `${formatCount(hit.downloads, MODRINTH_DOWNLOAD_FORMS)} · ${formatCount(hit.follows, MODRINTH_FOLLOW_FORMS)}`
})

const versionBadge = computed((): string =>
  props.hit?.latest_version ?? props.details?.versions[0]?.version_number ?? '')

function loaderLabel(loader: string): string {
  return LOADER_LABELS[loader as ModLoaderKind] ?? loader
}

const loaderBadges = computed((): string[] => {
  const loaders = new Set<string>()
  for (const version of props.details?.versions ?? []) {
    for (const loader of version.loaders) loaders.add(loaderLabel(loader))
  }
  return [...loaders]
})

const categoryBadges = computed((): string[] =>
  (props.details?.project.categories ?? []).map((category: string): string => MODRINTH_CATEGORY_LABELS[category] ?? category))

const licenseText = computed((): string => {
  const license = props.details?.project.license
  if (!license) return ''
  return license.name ?? license.id
})

const sideText = computed((): string => {
  const project = props.details?.project
  if (!project) return ''
  const sideLabel = (side: ModrinthSide | null): string =>
    side === null ? 'неизвестно' : sideLabels[side]
  return `Клиент: ${sideLabel(project.client_side)} · Сервер: ${sideLabel(project.server_side)}`
})

const descriptionText = computed((): string =>
  props.details?.project.description ?? props.hit?.description ?? '')

const links = computed((): { label: string; url: string }[] => {
  const project = props.details?.project
  if (!project) return []
  const result: { label: string; url: string }[] = []
  if (project.source_url) result.push({ label: 'Исходный код', url: project.source_url })
  if (project.issues_url) result.push({ label: 'Сообщить об ошибке', url: project.issues_url })
  if (project.wiki_url) result.push({ label: 'Вики', url: project.wiki_url })
  if (project.discord_url) result.push({ label: 'Discord', url: project.discord_url })
  return result
})

const errorText = computed((): string =>
  props.loadError || 'Не удалось загрузить информацию о моде')

function hasChangelog(version: ModrinthVersion): boolean {
  return version.changelog !== null && version.changelog !== ''
}

function toggleChangelog(versionId: string): void {
  const next = new Set(expandedChangelogs.value)
  if (next.has(versionId)) {
    next.delete(versionId)
  } else {
    next.add(versionId)
  }
  expandedChangelogs.value = next
}

watch((): boolean => props.visible, (visible: boolean): void => {
  if (visible) {
    expandedChangelogs.value = new Set()
    visibleVersionsLimit.value = VERSIONS_STEP
  }
})

async function handleLink(url: string): Promise<void> {
  try {
    await openExternalUrl(url)
  } catch (e: unknown) {
    notification.show(getErrorMessage(e))
  }
}
</script>

<template>
  <PopupShell :visible="visible" aria-label="Страница проекта Modrinth" panel-class="modrinth-popup" @close="emit('close')">
    <div class="modrinth-popup__head">
      <ModrinthIcon :src="hit?.icon_url ?? null" :title="titleText" size="lg" />
      <div class="modrinth-popup__head-info">
        <div class="modrinth-popup__head-row">
          <h3 class="modrinth-popup__title">{{ titleText }}</h3>
          <span v-if="authorText" class="modrinth-popup__author">{{ authorText }}</span>
        </div>
        <div class="modrinth-popup__badges">
          <span v-if="versionBadge" class="modrinth-popup__badge">{{ versionBadge }}</span>
          <span v-for="loader in loaderBadges" :key="loader" class="modrinth-popup__badge">{{ loader }}</span>
          <span v-if="licenseText" class="modrinth-popup__badge modrinth-popup__badge--quiet">{{ licenseText }}</span>
          <span v-for="category in categoryBadges" :key="category" class="modrinth-popup__badge modrinth-popup__badge--quiet">
            {{ category }}
          </span>
        </div>
        <p v-if="statText" class="modrinth-popup__meta">{{ statText }}</p>
      </div>
      <ModrinthInstallActions
        class="modrinth-popup__action"
        :is-installed="isInstalled"
        :update-version="updateVersion"
        :is-busy="isBusy"
        :is-busy-any="isBusyAny"
        @update="emit('update')"
        @install="emit('install')"
      />
      <Button v-focus class="btn-quiet modrinth-popup__close" @click="emit('close')">
        Закрыть
      </Button>
    </div>

    <div v-if="actionError" class="modrinth-popup__action-error" role="alert">{{ actionError }}</div>

    <div v-if="isLoading" class="modrinth-popup__loading">
      <Preloader local text="Загрузка информации..." />
    </div>

    <div v-else-if="details" class="modrinth-popup__content">
      <p class="modrinth-popup__description">{{ descriptionText }}</p>

      <div class="modrinth-popup__info">
        <p class="modrinth-popup__info-row">
          <span v-if="licenseText" class="modrinth-popup__info-item">Лицензия: {{ licenseText }}</span>
          <span class="modrinth-popup__info-item">Создан: {{ formatDate(details.project.date_created) }}</span>
          <span class="modrinth-popup__info-item">Обновлён: {{ formatDate(details.project.date_modified) }}</span>
        </p>
        <p class="modrinth-popup__info-row">
          <span class="modrinth-popup__info-item">{{ sideText }}</span>
        </p>
      </div>

      <MarkdownText
        class="modrinth-popup__body"
        :source="details.project.body"
        :base-url="MODRINTH_BASE_URL"
        @link-error="notification.show"
      />

      <h4 class="modrinth-popup__versions-title">Версии ({{ details.versions.length }})</h4>
      <p v-if="details.versions_failed" class="modrinth-popup__versions-warning">
        Список версий не загрузился, проверьте соединение и откройте мод ещё раз
      </p>
      <div v-if="details.versions.length > 0" class="modrinth-popup__versions">
        <div v-for="version in visibleVersions" :key="version.id" class="modrinth-popup__version">
          <div class="modrinth-popup__version-head">
            <div class="modrinth-popup__version-title">
              <span class="modrinth-popup__version-number">{{ version.version_number }}</span>
              <span v-for="loader in version.loaders" :key="loader" class="modrinth-popup__badge">
                {{ loaderLabel(loader) }}
              </span>
              <span v-for="gameVersion in version.game_versions" :key="gameVersion" class="modrinth-popup__version-game">
                {{ gameVersion }}
              </span>
            </div>
            <Button
              class="btn-secondary modrinth-popup__version-install"
              :is-loading="isBusy && version.id === installingVersionId"
              :is-disabled="isBusyAny"
              @click="emit('install-version', version.id)"
            >
              Установить
            </Button>
          </div>
          <span class="modrinth-popup__version-meta">
            {{ versionTypeLabels[version.version_type] }} ·
            {{ version.loaders.join(', ') }} ·
            {{ formatDate(version.date_published) }} ·
            {{ formatCount(version.downloads, MODRINTH_DOWNLOAD_FORMS) }}
          </span>
          <Button
            v-if="hasChangelog(version)"
            class="btn-quiet modrinth-popup__changelog-toggle"
            @click="toggleChangelog(version.id)"
          >
            {{ expandedChangelogs.has(version.id) ? 'Скрыть изменения' : 'Изменения' }}
          </Button>
          <MarkdownText
            v-if="hasChangelog(version) && expandedChangelogs.has(version.id)"
            class="modrinth-popup__changelog"
            :source="version.changelog ?? ''"
            :base-url="MODRINTH_BASE_URL"
            @link-error="notification.show"
          />
        </div>
        <Button
          v-if="hiddenVersionsCount > 0"
          class="btn-quiet modrinth-popup__versions-more"
          @click="showMoreVersions"
        >
          Показать ещё ({{ hiddenVersionsCount }})
        </Button>
      </div>
    </div>

    <LoadErrorRow
      v-else
      class="modrinth-popup__error"
      :message="errorText"
      @retry="emit('retry')"
    />

    <div v-if="links.length > 0" class="modrinth-popup__footer">
      <Button
        v-for="link in links"
        :key="link.url"
        class="btn-secondary modrinth-popup__link"
        @click="handleLink(link.url)"
      >
        {{ link.label }}
      </Button>
    </div>
  </PopupShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.modrinth-popup {
  @include mixins.popup-card-column(none, min(680px, calc(100vw - var(--space-32))), min(560px, calc(100vh - var(--space-32))));

  &__head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-12);
    flex-shrink: 0;
  }

  &__head-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  &__head-row {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  &__title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-title);
    line-height: var(--leading-title);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
    overflow-wrap: anywhere;
  }

  &__author {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
  }

  &__badges {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-8);
  }

  &__badge {
    @include mixins.badge;

    flex-shrink: 0;

    &--quiet {
      @include mixins.badge($tone: quiet);
    }
  }

  &__meta {
    @include mixins.caption-hint(left);
  }

  &__close {
    flex-shrink: 0;
  }

  &__action {
    flex-shrink: 0;
  }

  &__content {
    display: flex;
    flex-direction: column;
    gap: var(--element-gap);
    flex: 1 1 0;
    min-height: 0;
    overflow-y: auto;
    padding-right: var(--space-4);
  }

  &__loading {
    position: relative;
    flex: 1 1 0;
    min-height: var(--skeleton-card-height);
  }

  &__info {
    @include mixins.subtle-card-column;

    flex-shrink: 0;
  }

  &__info-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-12);
    margin: 0;
    font-size: var(--text-caption);
    line-height: var(--leading-body);
  }

  &__info-item {
    color: var(--login-text-secondary);
  }

  &__description {
    margin: 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--login-text-secondary);
  }

  &__body {
    @include mixins.subtle-card;

    flex-shrink: 0;
    font-size: var(--text-caption);
    line-height: var(--leading-body);
    color: var(--login-text-secondary);
  }

  &__versions-title {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--text-heading-xs);
    line-height: var(--leading-heading-xs);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__versions-warning {
    @include mixins.caption-hint(left);

    color: var(--error);
  }

  &__versions {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  &__versions-more {
    min-height: var(--control-height-sm);
    padding: var(--space-4) var(--space-12);
  }

  &__version {
    @include mixins.subtle-card-column;

    align-items: flex-start;
    text-align: left;
  }

  &__version-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-8);
    width: 100%;
  }

  &__version-title {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-8);
    min-width: 0;
  }

  &__version-game {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
  }

  &__version-install {
    flex-shrink: 0;
    min-height: var(--control-height-sm);
    padding: var(--space-4) var(--space-12);
  }

  &__action-error {
    @include mixins.error-box;

    flex-shrink: 0;
  }

  &__version-number {
    font-family: var(--font-mono);
    font-size: var(--text-mono);
    line-height: var(--leading-mono);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
    overflow-wrap: anywhere;
  }

  &__version-meta {
    @include mixins.caption-hint(left);
  }

  &__changelog-toggle {
    min-height: var(--control-height-sm);
    padding: var(--space-4) var(--space-12);
  }

  &__changelog {
    @include mixins.subtle-card(var(--space-8) var(--space-12));

    width: 100%;
    max-height: calc(var(--space-48) * 5);
    overflow-y: auto;
    text-align: left;
    font-size: var(--text-caption);
    line-height: var(--leading-body);
    color: var(--login-text-secondary);
  }

  &__footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-start;
    gap: var(--space-4);
    padding-top: var(--space-8);
    border-top: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  &__link {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  &__error {
    flex-shrink: 0;
  }
}
</style>
