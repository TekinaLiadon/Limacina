<script setup lang="ts">
import { Skeleton, type GameOptions } from '@/06-shared'

import { GameCheckboxField } from './fields'

const props = withDefaults(defineProps<{
  options: GameOptions
  availablePacks: string[]
  isLoading?: boolean
}>(), {
  isLoading: false,
})

const emit = defineEmits<{ 'update:options': [GameOptions] }>()

const packLabel = (packId: string): string => packId.replace(/^file\//, '')

const isPackEnabled = (packId: string): boolean => props.options.resourcePacks.includes(packId)

const togglePack = (packId: string): void => {
  const current = props.options.resourcePacks
  emit('update:options', {
    ...props.options,
    resourcePacks: isPackEnabled(packId)
      ? current.filter((p) => p !== packId)
      : [...current, packId],
  })
}
</script>

<template>
  <div class="resource-packs-options">
    <template v-if="isLoading">
      <Skeleton v-for="index in 3" :key="index" variant="line" />
    </template>
    <template v-else>
      <template v-if="availablePacks.length === 0">
        <p class="resource-packs-options__empty">
          В папке resourcepacks нет ресурсных пакетов
        </p>
        <p class="resource-packs-options__hint">
          Положите архивы в папку resourcepacks профиля и вернитесь на этот экран
        </p>
      </template>
      <template v-else>
        <div class="resource-packs-options__list">
          <GameCheckboxField
            v-for="packId in availablePacks"
            :key="packId"
            :label="packLabel(packId)"
            :model-value="isPackEnabled(packId)"
            @update:model-value="togglePack(packId)"
          />
        </div>
      </template>
    </template>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.resource-packs-options {
  display: flex;
  flex-direction: column;
  gap: var(--space-16);
  width: 100%;

  &__list {
    display: flex;
    flex-direction: column;
    width: 100%;

    > .game-checkbox-field {
      display: flex;
      align-items: center;
      min-height: var(--nav-row-height);

      & + .game-checkbox-field {
        border-top: 1px solid var(--border-subtle);
      }
    }
  }

  &__empty {
    @include mixins.caption-hint(left);
  }

  &__hint {
    @include mixins.caption-hint(left);
  }
}
</style>
