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
        class="modrinth-search__submit"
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
          :options="MODRINTH_SORTS"
          :aria-labelledby="sortLabelId"
          width="var(--filter-control-width)"
          @update:model-value="emit('update:sort', $event)"
        />
      </div>
      <MultiSelect
        :model-value="props.categories"
        class="modrinth-search__categories"
        :options="MODRINTH_CATEGORIES"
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
@use '@/01-app/assets/mixins';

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
    @include mixins.search-field-icon;
  }

  &__input {
    @include mixins.search-field-input;

    flex: 0 1 calc(var(--filter-control-width) * 2);
    min-width: 0;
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
    @include mixins.text(body-sm, muted);

    flex-shrink: 0;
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
