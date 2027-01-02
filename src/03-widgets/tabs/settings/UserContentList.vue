<script setup lang="ts" generic="T">
import { computed } from 'vue'
import {
  Button,
  Icon,
  IconButton,
  Skeleton,
  formatLongDate,
  getPathBaseName,
  type UserContentItem,
} from '@/06-shared'

import EmptyState from '@/03-widgets/common/EmptyState.vue'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'

interface UserContentRow<T> {
  item: T
  key: string | number
  active: boolean
  id: number | null
  url: string
  name: string
  createdAt: string | null
  hasContent: boolean
}

const props = withDefaults(defineProps<{
  title: string
  items: readonly T[]
  isLoading?: boolean
  error?: string
  showTitle?: boolean
  emptyTitle?: string
  emptyHint?: string
  activeLabel?: string
  deleteLabel?: string
  isMutating?: boolean
  groupLabel?: string
  itemKey?: (item: T) => string | number
  isActive?: (item: T) => boolean
}>(), {
  isLoading: false,
  error: '',
  showTitle: true,
  emptyTitle: 'Загруженных моделей пока нет',
  emptyHint: 'Загрузите первую модель кнопкой выше, она появится в этом списке',
  activeLabel: 'Выбрана',
  deleteLabel: 'Удалить модель',
  isMutating: false,
})

const emit = defineEmits<{
  activate: [item: T]
  copy: [url: string]
  delete: [id: number]
  retry: []
}>()

const contentOf = (item: T): UserContentItem | null => {
  if (typeof item !== 'object' || item === null) return null
  if (!('url' in item) || typeof item.url !== 'string') return null
  if (!('id' in item) || (item.id !== null && typeof item.id !== 'number')) return null
  const activeValue = 'active' in item ? item.active : undefined
  const createdAtValue = 'createdAt' in item ? item.createdAt : undefined
  return {
    id: item.id,
    url: item.url,
    active: activeValue === true,
    createdAt: typeof createdAtValue === 'string' ? createdAtValue : null,
  }
}

const rows = computed((): UserContentRow<T>[] =>
  props.items.map((item, index) => {
    const content = contentOf(item)
    return {
      item,
      key: props.itemKey ? props.itemKey(item) : content?.id ?? content?.url ?? index,
      active: props.isActive ? props.isActive(item) : content?.active === true,
      id: content?.id ?? null,
      url: content?.url ?? '',
      name: content ? getPathBaseName(content.url) : '',
      createdAt: content?.createdAt ?? null,
      hasContent: content !== null,
    }
  }),
)

const deleteItem = (id: number | null): void => {
  if (id !== null) emit('delete', id)
}
</script>

<template>
  <div class="user-content-list">
    <div v-if="showTitle" class="user-content-list__title">{{ title }}</div>

    <div v-if="isLoading" class="user-content-list__items" aria-hidden="true">
      <div v-for="index in 3" :key="index" class="user-content-list__item">
        <Skeleton variant="line" height="var(--control-height)" />
      </div>
    </div>
    <LoadErrorRow
      v-else-if="error !== ''"
      :message="error ?? ''"
      :is-loading="isLoading ?? false"
      @retry="emit('retry')"
    />
    <ul
      v-else-if="rows.length > 0"
      class="user-content-list__items"
      :role="props.groupLabel !== undefined ? 'group' : undefined"
      :aria-label="props.groupLabel"
    >
      <li
        v-for="row in rows"
        :key="row.key"
        class="user-content-list__item"
        :class="{
          'user-content-list__item--active': row.active,
          'user-content-list__item--custom': $slots.item !== undefined,
        }"
      >
        <slot v-if="$slots.item" name="item" :item="row.item" :active="row.active" />
        <template v-else-if="row.hasContent">
          <span class="user-content-list__info">
            <span class="user-content-list__name">{{ row.name }}</span>
            <span v-if="row.createdAt" class="user-content-list__date">{{ formatLongDate(row.createdAt) }}</span>
          </span>
          <span v-if="row.active" class="user-content-list__badge">{{ props.activeLabel }}</span>
          <template v-else-if="row.id != null">
            <Button
              class="btn-secondary btn-sm user-content-list__activate"
              :is-loading="props.isMutating"
              :is-disabled="props.isMutating"
              @click="emit('activate', row.item)"
            >
              Активировать
            </Button>
            <IconButton
              label="Копировать ссылку"
              :disabled="props.isMutating"
              @click="emit('copy', row.url)"
            >
              <Icon type="copy" />
            </IconButton>
            <IconButton
              :label="props.deleteLabel"
              :disabled="props.isMutating"
              @click="deleteItem(row.id)"
            >
              <Icon type="trash" />
            </IconButton>
          </template>
        </template>
      </li>
    </ul>
    <EmptyState
      v-else-if="props.emptyTitle !== '' || props.emptyHint !== ''"
      class="user-content-list__empty"
      :title="props.emptyTitle"
      :text="props.emptyHint"
    />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.user-content-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);

  &__title {
    @include mixins.text(heading-xs, primary);
  }

  &__items {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  &__item {
    @include mixins.subtle-card(var(--pad-control));

    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: var(--control-height-lg);

    &--active {
      background: var(--accent-active-bg);
    }

    &--custom {
      display: block;
      min-height: 0;
      padding: 0;
      border-radius: 0;
      background: none;
      box-shadow: none;
    }
  }

  &__info {
    @include mixins.truncate;

    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
  }

  &__name {
    @include mixins.text(button, primary);
  }

  &__date {
    @include mixins.text(caption, muted);
  }

  &__badge {
    @include mixins.badge(var(--accent-text));

    margin-left: auto;
    background: var(--accent-active-bg);
    font-weight: var(--weight-medium);
  }

  &__activate {
    flex-shrink: 0;
  }
}
</style>
