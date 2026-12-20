<script setup lang="ts">
import { useId } from 'vue'
import { Button, Dropdown, Icon, Input, MultiSelect } from '@/06-shared'
import { MODRINTH_CATEGORIES, MODRINTH_SORTS } from '@/04-features'

const props = defineProps<{
  query: string
  sort: string
  categories: string[]
  isSearching: boolean
}>()

const emit = defineEmits<{
  'update:query': [query: string]
  'update:sort': [sort: string]
  'update:categories': [categories: string[]]
  search: []
}>()

const sortOptions = MODRINTH_SORTS.map((option) => ({
  title: option.label,
  value: option.value,
}))

const categoryOptions = MODRINTH_CATEGORIES.map((option) => ({
  title: option.label,
  value: option.value,
}))

const sortLabelId = useId()
</script>

<template>
  <div class="modrinth-search">
    <div class="modrinth-search__query">
      <span class="modrinth-search__search-icon" aria-hidden="true">
        <Icon type="search" />
      </span>
      <Input
        :model-value="props.query"
        class="modrinth-search__input"
        placeholder="Поиск модов Modrinth"
        aria-label="Поиск модов Modrinth"
        @update:model-value="emit('update:query', $event)"
        @keydown.enter="emit('search')"
      />
      <Button
        class="btn-primary modrinth-search__submit"
        :is-loading="props.isSearching"
        @click="emit('search')"
      >
        Найти
      </Button>
    </div>
    <div class="modrinth-search__filters">
      <div class="modrinth-search__sort">
        <span :id="sortLabelId" class="modrinth-search__sort-prefix">Сортировка:&nbsp;</span>
        <Dropdown
          :model-value="props.sort"
          class="modrinth-search__sort-select"
          :options="sortOptions"
          :aria-labelledby="sortLabelId"
          width="var(--filter-control-width)"
          @update:model-value="emit('update:sort', $event)"
        />
      </div>
      <MultiSelect
        :model-value="props.categories"
        class="modrinth-search__categories"
        :options="categoryOptions"
        placeholder="Категории"
        width="var(--filter-control-width)"
        clearable
        @update:model-value="emit('update:categories', $event)"
      />
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.modrinth-search {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);

  &__query {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-8);
  }

  &__search-icon {
    position: absolute;
    top: 50%;
    left: var(--space-12);
    display: inline-flex;
    width: var(--icon-size);
    height: var(--icon-size);
    color: var(--login-text-muted);
    transform: translateY(-50%);
    pointer-events: none;

    svg {
      width: 100%;
      height: 100%;
    }
  }

  &__input {
    flex: 1 1 auto;
    min-width: 0;

    .input__text {
      padding-left: calc(var(--icon-size) + var(--space-12) + var(--space-8));
    }
  }

  &__submit {
    flex-shrink: 0;
  }

  &__filters {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-8) var(--space-12);
  }

  &__sort {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-width: 0;
  }

  &__sort-prefix {
    flex-shrink: 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
    white-space: nowrap;
  }

  @include breakpoints.media-under-sm {
    &__query {
      flex-wrap: wrap;
    }

    &__input {
      flex: 1 1 auto;
    }

    &__sort,
    &__sort-select,
    &__categories {
      width: 100%;
      flex: 1 1 100%;
    }
  }
}
</style>
