<script setup lang="ts">
import {
  Button,
  Icon,
  Skeleton,
  formatLongDate,
  getPathBaseName,
  type UserContentItem,
} from '@/06-shared'

import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import ToolIconButton from './ToolIconButton.vue'

withDefaults(defineProps<{
  title: string
  items: UserContentItem[]
  isLoading?: boolean
  error?: string
  showTitle?: boolean
  emptyTitle?: string
  emptyHint?: string
  activeLabel?: string
  deleteLabel?: string
  isMutating?: boolean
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
  activate: [item: UserContentItem]
  copy: [url: string]
  delete: [id: number]
  retry: []
}>()

const itemName = (item: UserContentItem): string => getPathBaseName(item.url)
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
    <ul v-else-if="items.length > 0" class="user-content-list__items">
      <li
        v-for="item in items"
        :key="item.id ?? item.url"
        class="user-content-list__item"
        :class="{ 'user-content-list__item--active': item.active === true }"
      >
        <span class="user-content-list__info">
          <span class="user-content-list__name">{{ itemName(item) }}</span>
          <span v-if="item.createdAt" class="user-content-list__date">{{ formatLongDate(item.createdAt) }}</span>
        </span>
        <span v-if="item.active === true" class="user-content-list__badge">{{ activeLabel }}</span>
        <template v-else-if="item.id != null">
          <Button
            class="btn-secondary btn-sm user-content-list__activate"
            :is-loading="isMutating ?? false"
            :is-disabled="isMutating ?? false"
            @click="emit('activate', item)"
          >
            Активировать
          </Button>
          <ToolIconButton
            label="Копировать ссылку"
            :disabled="isMutating ?? false"
            @click="emit('copy', item.url)"
          >
            <Icon type="copy" />
          </ToolIconButton>
          <ToolIconButton
            :label="deleteLabel ?? 'Удалить модель'"
            :disabled="isMutating ?? false"
            @click="emit('delete', item.id)"
          >
            <Icon type="trash" />
          </ToolIconButton>
        </template>
      </li>
    </ul>
    <div v-else class="user-content-list__empty">
      <span class="user-content-list__empty-title">{{ emptyTitle }}</span>
      <span class="user-content-list__empty-hint">{{ emptyHint }}</span>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.user-content-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);

  &__title {
    font-family: var(--font-display);
    font-size: var(--text-heading-xs);
    line-height: var(--leading-heading-xs);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__items {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  &__item {
    @include mixins.subtle-card(var(--space-8) var(--space-12));

    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: var(--control-height-lg);

    &--active {
      background: var(--accent-active-bg);
    }
  }

  &__info {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  &__name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__date {
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);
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

  &__empty {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  &__empty-title {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__empty-hint {
    @include mixins.caption-hint(left);
  }
}
</style>
