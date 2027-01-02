<script setup lang="ts">
import { computed, ref } from 'vue'
import { NavRow, projectCoverUrl } from '@/06-shared'
import ShellMenu from './ShellMenu.vue'

const props = defineProps<{
  projects: string[]
  current: string
  serverOnline: boolean
  offlineProfile?: boolean
}>()

const emit = defineEmits<{
  'select-project': [project: string]
}>()

const shellMenuRef = ref<InstanceType<typeof ShellMenu> | null>(null)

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

defineExpose({
  focus: (): void => {
    shellMenuRef.value?.focus()
  },
})
</script>

<template>
  <ShellMenu
    ref="shellMenuRef"
    class="project-menu"
    label="Проект"
    :row-count="rowCount"
    @confirm="confirmRow"
  >
    <template #default="{ menuId, activeIndex, setActiveIndex }">
      <NavRow
        v-for="(project, index) in projects"
        :id="`${menuId}-row-${index}`"
        :key="project"
        role="menuitem"
        class="project-menu__item"
        :class="{
          'project-menu__item--current': isCurrent(project),
          'project-menu__item--active': index === activeIndex,
        }"
        label=""
        :active="isCurrent(project)"
        tabindex="-1"
        @select="selectProject(project)"
        @mouseenter="setActiveIndex(index)"
      >
        <template #leading>
          <img class="project-menu__cover" :src="projectCoverUrl" alt="" aria-hidden="true">
          <span class="project-menu__body">
            <span class="project-menu__title">{{ project }}</span>
            <span v-if="isCurrent(project)" class="project-menu__status">{{ statusOf(project) }}</span>
          </span>
        </template>
        <template #trailing>
          <span v-if="isCurrent(project)" class="project-menu__check" aria-hidden="true">
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
              <path d="M3 8.5 6.5 12 13 4.5" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </span>
        </template>
      </NavRow>
    </template>
  </ShellMenu>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.project-menu {
  &__item.nav-row {
    --nav-row-offset: 0;

    height: var(--project-card-height);
    padding: 0 var(--space-8);

    .nav-row__label {
      display: none;
    }

    .nav-row__leading {
      flex: 1;
      min-width: 0;
    }
  }

  &__item--active.nav-row {
    background: var(--surface-hover);
  }

  &__item--current.nav-row {
    background: var(--accent-active-bg);
    color: var(--login-text-primary);
  }

  &__cover {
    @include mixins.box(calc(var(--control-height) - var(--space-4)), var(--radius-badge), false);

    display: block;
    background: var(--surface-active);
    object-fit: cover;
  }

  &__body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    margin-left: var(--space-8);
    gap: var(--space-2);
  }

  &__title {
    @include mixins.text(button, primary);
    @include mixins.truncate;

    font-weight: var(--weight-semibold);
  }

  &__status {
    @include mixins.text(caption, muted);
    @include mixins.truncate;
  }

  &__check {
    @include mixins.shell-menu-check;
  }
}
</style>
