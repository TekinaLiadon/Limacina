<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { projectCoverUrl, useListboxNavigation } from '@/06-shared'

const props = defineProps<{
  projects: string[]
  current: string
  direction: 'up' | 'down'
  serverOnline: boolean
  offlineProfile?: boolean
}>()

const emit = defineEmits<{
  'select-project': [project: string]
}>()

const panelRef = ref<HTMLElement | null>(null)
const menuId = useId()

const rowCount = computed((): number => props.projects.length)

const isCurrent = (project: string): boolean =>
  props.projects.includes(props.current) && project === props.current

const statusOf = (project: string): string => {
  if (!isCurrent(project)) return ''
  if (props.offlineProfile === true) return 'Локальный профиль'
  return props.serverOnline ? 'Сервер онлайн' : 'Сервер недоступен'
}

const selectProject = (project: string): void => {
  emit('select-project', project)
}

const confirmRow = (index: number): void => {
  const project = props.projects[index]
  if (project === undefined) return
  selectProject(project)
}

const { activeIndex, confirmActive, navigationActions } = useListboxNavigation(
  (): number => rowCount.value,
  panelRef,
  confirmRow,
)

const menuActions: Record<string, () => void> = {
  ...navigationActions,
  ' ': confirmActive,
}

const handleMenuKeydown = (event: KeyboardEvent): void => {
  const action = menuActions[event.key]
  if (!action) return
  event.preventDefault()
  action()
}

defineExpose({
  focus: (): void => {
    panelRef.value?.focus()
  },
})
</script>

<template>
  <div
    ref="panelRef"
    class="project-menu"
    :class="`project-menu--${direction}`"
    role="menu"
    aria-label="Проект"
    tabindex="0"
    :aria-activedescendant="projects.length ? `${menuId}-row-${activeIndex}` : undefined"
    @keydown="handleMenuKeydown"
  >
    <div
      v-for="(project, index) in projects"
      :id="`${menuId}-row-${index}`"
      :key="project"
      role="menuitem"
      class="project-menu__item"
      :class="{
        'project-menu__item--current': isCurrent(project),
        'project-menu__item--active': index === activeIndex,
      }"
      :aria-current="isCurrent(project) ? 'true' : undefined"
      tabindex="-1"
      @click="selectProject(project)"
      @mouseenter="activeIndex = index"
    >
      <img class="project-menu__cover" :src="projectCoverUrl" alt="" aria-hidden="true">

      <span class="project-menu__body">
        <span class="project-menu__title">{{ project }}</span>
        <span v-if="isCurrent(project)" class="project-menu__status">{{ statusOf(project) }}</span>
      </span>

      <span v-if="isCurrent(project)" class="project-menu__check" aria-hidden="true">
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M3 8.5 6.5 12 13 4.5" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </span>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.project-menu {
  @include mixins.menu-panel;
  @include mixins.shell-menu;

  width: 216px;

  &__item {
    @include mixins.shell-menu-item;

    height: 56px;

    &--active {
      background: var(--surface-hover);
    }

    &--current {
      background: var(--accent-active-bg);
      color: var(--login-text-primary);
    }
  }

  &__cover {
    display: block;
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    border-radius: var(--radius-badge);
    background: var(--surface-active);
    object-fit: cover;
  }

  &__body {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: var(--space-2);
  }

  &__title {
    overflow: hidden;
    color: var(--login-text-primary);
    font-size: var(--text-button);
    font-weight: var(--weight-semibold);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__status {
    overflow: hidden;
    color: var(--login-text-muted);
    font-size: var(--text-caption);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__check {
    @include mixins.shell-menu-check;
  }
}
</style>
