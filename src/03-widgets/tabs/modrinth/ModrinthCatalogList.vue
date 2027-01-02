<script setup lang="ts">
import { computed } from 'vue'
import {
  Icon,
  Skeleton,
  formatCount,
  formatNumber,
  type ModrinthSearchHit,
} from '@/06-shared'
import { MODRINTH_DOWNLOAD_FORMS } from '@/04-features'

import EmptyState from '@/03-widgets/common/EmptyState.vue'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import ModrinthRow from './ModrinthRow.vue'

const props = defineProps<{
  hits: ModrinthSearchHit[]
  total: number
  versionNumbers: Record<string, string>
  searchVersionsFailed: boolean
  isSearching: boolean
  searchError: string
  actionError: string
  installedError: string
  isLoadingInstalled: boolean
  installedIds: Set<string>
  updates: Record<string, string>
  installingId: string | null
}>()

const emit = defineEmits<{
  install: [hit: ModrinthSearchHit]
  update: [projectId: string]
  details: [hit: ModrinthSearchHit]
  'retry-search': []
  'retry-installed': []
}>()

type RetryKind = 'search' | 'installed'

interface CatalogError {
  text: string
  retry: RetryKind[]
}

function metaText(hit: ModrinthSearchHit): string {
  const downloads = formatCount(hit.downloads, MODRINTH_DOWNLOAD_FORMS)
  return hit.author === null || hit.author === '' ? downloads : `${downloads} · ${hit.author}`
}

const errors = computed((): CatalogError[] => {
  const byText = new Map<string, CatalogError>()
  const add = (text: string, kinds: RetryKind[]): void => {
    if (text === '') return
    const existing = byText.get(text)
    if (existing === undefined) {
      byText.set(text, { text, retry: [...kinds] })
      return
    }
    for (const kind of kinds) {
      if (!existing.retry.includes(kind)) existing.retry.push(kind)
    }
  }
  add(props.searchError, ['search'])
  add(props.actionError, [])
  add(props.installedError, ['installed'])
  return Array.from(byText.values())
})

function retryBusy(kinds: RetryKind[]): boolean {
  const searching = kinds.includes('search') && props.isSearching
  const loadingInstalled = kinds.includes('installed') && props.isLoadingInstalled
  return searching || loadingInstalled
}

function retryError(kinds: RetryKind[]): void {
  for (const kind of kinds) {
    if (kind === 'search') emit('retry-search')
    if (kind === 'installed') emit('retry-installed')
  }
}

const hasSearchError = computed((): boolean => props.searchError !== '')
const showSkeleton = computed((): boolean => props.isSearching && props.hits.length === 0)
const showEmpty = computed((): boolean => !props.isSearching && props.hits.length === 0 && !hasSearchError.value)
const showList = computed((): boolean => props.hits.length > 0 && !hasSearchError.value)
</script>

<template>
  <div class="modrinth-catalog">
    <template v-for="error in errors" :key="error.text">
      <LoadErrorRow
        v-if="error.retry.length > 0"
        :message="error.text"
        :is-loading="retryBusy(error.retry)"
        @retry="retryError(error.retry)"
      />
      <div v-else class="modrinth-catalog__error" role="alert">{{ error.text }}</div>
    </template>
    <p v-if="props.searchVersionsFailed && !hasSearchError" class="modrinth-catalog__versions-hint">
      Версии модов не загрузились, значки версий могут отсутствовать
    </p>

    <div v-if="showSkeleton" class="modrinth-catalog__summary" aria-hidden="true">
      <Skeleton
        class="modrinth-catalog__summary-skeleton"
        width="var(--modrinth-summary-skeleton-width)"
        height="calc(var(--text-caption) * var(--leading-caption))"
      />
    </div>
    <div v-else-if="props.hits.length > 0 && !hasSearchError" class="modrinth-catalog__summary">
      <span class="modrinth-catalog__summary-text">Найдено: {{ formatNumber(props.total) }}</span>
    </div>

    <EmptyState
      v-if="showEmpty"
      title="Ничего не найдено"
      text="Измените запрос или выберите другие категории"
    >
      <template #icon>
        <Icon type="search" />
      </template>
    </EmptyState>
    <div v-else-if="showSkeleton" class="modrinth-catalog__list" aria-hidden="true">
      <div v-for="index in 6" :key="index" class="modrinth-row">
        <Skeleton variant="list-item" icon-shape="square" :lines="4" flat size="lg" />
      </div>
    </div>
    <TransitionGroup v-else-if="showList" name="modrinth-rows" tag="div" class="modrinth-catalog__list">
      <ModrinthRow
        v-for="(hit, index) in props.hits"
        :key="hit.project_id"
        variant="catalog"
        :style="{ '--modrinth-row-index': String(Math.min(index, 11)) }"
        :icon-url="hit.icon_url"
        :title="hit.title"
        :version-text="props.versionNumbers[hit.project_id] ?? ''"
        :update-version="props.updates[hit.project_id] ?? ''"
        :is-installed="props.installedIds.has(hit.project_id)"
        :is-busy="props.installingId === hit.project_id"
        :is-busy-any="props.installingId !== null"
        :meta-text="metaText(hit)"
        :description="hit.description"
        @update="emit('update', hit.project_id)"
        @install="emit('install', hit)"
        @details="emit('details', hit)"
      />
    </TransitionGroup>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.modrinth-catalog {
  display: flex;
  flex-direction: column;
  gap: var(--element-gap);

  &__summary {
    display: flex;
    justify-content: flex-end;
  }

  &__summary-text {
    @include mixins.text(caption, muted, left);
  }

  &__error {
    @include mixins.notice(error);

    flex-shrink: 0;
  }

  &__versions-hint {
    @include mixins.text(caption, muted, left);
  }

  &__list {
    @include mixins.card-surface;

    display: flex;
    flex-direction: column;
    padding: var(--space-4) 0;
  }
}

.modrinth-rows-enter-active {
  transition: opacity var(--duration-base) var(--ease-out), transform var(--duration-base) var(--ease-out);
  transition-delay: calc(var(--modrinth-row-index, 0) * var(--stagger-step));
}

.modrinth-rows-enter-from {
  opacity: 0;
  transform: translateY(var(--space-8));
}
</style>
