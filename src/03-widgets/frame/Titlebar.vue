<script setup lang="ts">
import { computed } from 'vue'
import { useAccountsStore, useCoreStore } from '@/05-entities'
import { useWindowControls } from '@/04-features'
import ThemeModeToggle from '@/03-widgets/theme/ThemeModeToggle.vue'
import Pill from '@/03-widgets/common/Pill.vue'
import { Icon, IconButton, eventRect, projectCoverUrl } from '@/06-shared'

const props = defineProps<{
  view: 'spine' | 'bottom'
  labels?: boolean
}>()

const emit = defineEmits<{
  'open-project': [rect: DOMRect]
  'open-account': [rect: DOMRect]
}>()

const coreStore = useCoreStore()
const accountsStore = useAccountsStore()
const { isMaximized, minimize, toggleMaximize, close } = useWindowControls()

const accountName = computed((): string => accountsStore.currentUsername)
const hasAccounts = computed((): boolean => accountName.value !== '')
const showLabels = computed((): boolean => props.labels !== false)
const projectLabel = computed((): string => (showLabels.value ? coreStore.currentProject : ''))
const accountLabel = computed((): string => (showLabels.value ? accountName.value : ''))

const emitRect = (event: MouseEvent, name: 'open-project' | 'open-account'): void => {
  const rect = eventRect(event)
  if (rect === null) return
  if (name === 'open-project') {
    emit('open-project', rect)
    return
  }
  emit('open-account', rect)
}

const handleProjectClick = (event: MouseEvent): void => emitRect(event, 'open-project')
const handleAccountClick = (event: MouseEvent): void => emitRect(event, 'open-account')
</script>

<template>
  <header class="titlebar" :class="{ 'titlebar--compact': !showLabels }" data-tauri-drag-region>
    <img class="titlebar__sign" src="/icon.svg" alt="" aria-hidden="true">
    <span class="titlebar__caption">Limacina</span>
    <span v-if="coreStore.version && showLabels" class="titlebar__version">v{{ coreStore.version }}</span>

    <Pill
      v-if="view === 'bottom' && coreStore.hasProjects"
      class="titlebar__project-pill"
      :label="projectLabel"
      aria-label="Проект"
      @select="handleProjectClick"
    >
      <template #leading>
        <img class="titlebar__project-cover" :src="projectCoverUrl" alt="" aria-hidden="true">
      </template>
      <template #trailing>
        <Icon v-if="showLabels" class="titlebar__project-chevron" type="chevron-down" />
      </template>
    </Pill>

    <div class="titlebar__actions">
      <ThemeModeToggle variant="icons" />

      <Pill
        v-if="view === 'bottom' && hasAccounts"
        class="titlebar__account-pill"
        :label="accountLabel"
        aria-label="Аккаунт"
        @select="handleAccountClick"
      >
        <template #leading>
          <img class="titlebar__account-avatar" :src="accountsStore.currentIdenticon" alt="" aria-hidden="true">
        </template>
      </Pill>

      <div class="titlebar__window-buttons">
        <IconButton
          class="titlebar__window-button"
          :size="36"
          label="Свернуть окно"
          tooltip=""
          @click="minimize"
        >
          <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <line x1="2" y1="6" x2="10" y2="6" />
          </svg>
        </IconButton>

        <IconButton
          class="titlebar__window-button"
          :size="36"
          :label="isMaximized ? 'Восстановить окно' : 'Развернуть окно'"
          tooltip=""
          @click="toggleMaximize"
        >
          <svg v-if="isMaximized" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <rect x="1.5" y="4" width="6.5" height="6.5" rx="1" />
            <path d="M4 4V2.5a1 1 0 0 1 1-1h4.5a1 1 0 0 1 1 1V7a1 1 0 0 1-1 1H8" />
          </svg>
          <svg v-else viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <rect x="2" y="2" width="8" height="8" rx="1" />
          </svg>
        </IconButton>

        <IconButton
          class="titlebar__window-button titlebar__window-button--close"
          :size="36"
          label="Закрыть окно"
          tooltip=""
          @click="close"
        >
          <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <line x1="2" y1="2" x2="10" y2="10" />
            <line x1="10" y1="2" x2="2" y2="10" />
          </svg>
        </IconButton>
      </div>
    </div>
  </header>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.titlebar {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--space-8);
  height: var(--titlebar-height);
  padding: 0 0 0 var(--space-16);
  user-select: none;

  &::after {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: 1px;
    background: var(--border-subtle);
    content: '';
    pointer-events: none;
  }

  &__sign {
    width: var(--icon-size);
    height: var(--icon-size);
    flex-shrink: 0;
  }

  &__caption {
    @include mixins.text(body-sm, secondary);
  }

  &__version {
    @include mixins.text(caption, muted);
  }

  &__actions {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin-left: auto;
  }

  &__project-pill.pill,
  &__account-pill.pill {
    flex-shrink: 0;
    max-width: calc(var(--project-card-width) - var(--space-24));

    .pill__label:empty {
      display: none;
    }
  }

  &__project-pill {
    margin-left: calc(var(--space-4) + var(--space-2));
  }

  &__account-pill {
    margin-right: var(--space-4);
  }

  &__project-cover,
  &__account-avatar {
    @include mixins.box(var(--space-24), var(--radius-badge), false);

    display: block;
  }

  &__project-cover {
    background: var(--surface-active);
    object-fit: cover;
  }

  &__account-avatar {
    image-rendering: pixelated;
  }

  &__project-chevron {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__window-buttons {
    display: flex;
    align-items: center;
    margin-left: calc(var(--space-8) + var(--space-2));
  }

  &__window-button.icon-button {
    width: var(--window-button-width);
    height: var(--titlebar-height);
    border-radius: 0;
    color: var(--login-text-secondary);

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__window-button--close.icon-button {
    color: var(--login-text-primary);

    &:hover:not(:disabled) {
      background: var(--login-accent);
      color: var(--text-on-accent);
    }
  }
}
</style>
