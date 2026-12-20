<script setup lang="ts">
import { computed } from 'vue'
import { useAccountsStore, useCoreStore } from '@/05-entities'
import { useWindowControls } from '@/04-features'
import ThemeModeToggle from '@/03-widgets/theme/ThemeModeToggle.vue'
import { generateIdenticon, projectCoverUrl } from '@/06-shared'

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
const accountIdenticon = computed((): string => (accountName.value ? generateIdenticon(accountName.value) : ''))

const hasAccounts = computed((): boolean => accountName.value !== '')

const showLabels = computed((): boolean => props.labels !== false)

const emitRect = (event: MouseEvent, name: 'open-project' | 'open-account'): void => {
  const target = event.currentTarget
  if (!(target instanceof HTMLElement)) return

  const rect = target.getBoundingClientRect()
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

    <button
      v-if="view === 'bottom' && coreStore.hasProjects"
      type="button"
      class="titlebar__project-pill"
      aria-label="Проект"
      @click="handleProjectClick"
    >
      <img class="titlebar__project-cover" :src="projectCoverUrl" alt="" aria-hidden="true">
      <span v-if="showLabels" class="titlebar__pill-label">{{ coreStore.currentProject }}</span>
      <svg v-if="showLabels" class="titlebar__project-chevron" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
        <path d="M3.5 5.5 7 9l3.5-3.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </button>

    <div class="titlebar__actions">
      <ThemeModeToggle variant="icons" />

      <button
        v-if="view === 'bottom' && hasAccounts"
        type="button"
        class="titlebar__account-pill"
        aria-label="Аккаунт"
        @click="handleAccountClick"
      >
        <img class="titlebar__account-avatar" :src="accountIdenticon" alt="" aria-hidden="true">
        <span v-if="showLabels" class="titlebar__pill-label">{{ accountName }}</span>
      </button>

      <div class="titlebar__window-buttons">
        <button
          type="button"
          class="titlebar__window-button"
          aria-label="Свернуть окно"
          @click="minimize"
        >
          <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <line x1="2" y1="6" x2="10" y2="6" />
          </svg>
        </button>

        <button
          type="button"
          class="titlebar__window-button"
          :aria-label="isMaximized ? 'Восстановить окно' : 'Развернуть окно'"
          @click="toggleMaximize"
        >
          <svg v-if="isMaximized" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <rect x="1.5" y="4" width="6.5" height="6.5" rx="1" />
            <path d="M4 4V2.5a1 1 0 0 1 1-1h4.5a1 1 0 0 1 1 1V7a1 1 0 0 1-1 1H8" />
          </svg>
          <svg v-else viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <rect x="2" y="2" width="8" height="8" rx="1" />
          </svg>
        </button>

        <button
          type="button"
          class="titlebar__window-button titlebar__window-button--close"
          aria-label="Закрыть окно"
          @click="close"
        >
          <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
            <line x1="2" y1="2" x2="10" y2="10" />
            <line x1="10" y1="2" x2="2" y2="10" />
          </svg>
        </button>
      </div>
    </div>
  </header>
</template>

<style lang="scss">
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
    width: 18px;
    height: 18px;
    flex-shrink: 0;
  }

  &__caption {
    font-family: var(--font-body);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-regular);
    letter-spacing: var(--tracking-body);
    color: var(--login-text-secondary);
  }

  &__version {
    font-family: var(--font-body);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    font-weight: var(--weight-regular);
    letter-spacing: var(--tracking-caption);
    color: var(--login-text-muted);
  }

  &__actions {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin-left: auto;

    .theme-mode-toggle {
      gap: var(--space-4);
      padding: 0;
      border-radius: 0;
      background: transparent;
      box-shadow: none;

      .segmented__item {
        width: var(--control-height-sm);
        min-width: var(--control-height-sm);
        height: var(--control-height-sm);
        min-height: var(--control-height-sm);
        padding: 0;
        border-radius: var(--radius-card-lg);
        background: transparent;

        &:hover:not(:disabled, .segmented__item--active) {
          background: transparent;
        }

        &--active {
          background: var(--surface-light);
          box-shadow: none;
        }
      }
    }
  }

  &__project-pill,
  &__account-pill {
    display: flex;
    align-items: center;
    gap: calc(var(--space-4) + var(--space-2));
    height: 28px;
    padding: 0 var(--space-12) 0 var(--space-2);
    border: none;
    border-radius: var(--radius-pill);
    background: var(--surface-light);
    color: var(--login-text-secondary);
    font-family: inherit;
    font-size: var(--text-caption);
    line-height: var(--leading-body-sm);
    cursor: pointer;

    &:hover {
      background: var(--surface-hover);
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }
  }

  &__project-pill {
    flex-shrink: 0;
    margin-left: calc(var(--space-4) + var(--space-2));
    padding-right: calc(var(--space-8) + var(--space-2));
  }

  &__pill-label {
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__account-pill {
    flex-shrink: 0;
    margin-right: var(--space-4);
    padding-right: calc(var(--space-12) + var(--space-2));
  }

  &__project-cover {
    display: block;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-badge);
    background: var(--surface-active);
    object-fit: cover;
    flex-shrink: 0;
  }

  &__account-avatar {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-badge);
    image-rendering: pixelated;
    flex-shrink: 0;
  }



  &__project-chevron {
    width: 14px;
    height: 14px;
    margin-left: var(--space-2);
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__window-buttons {
    display: flex;
    align-items: center;
    margin-left: calc(var(--space-8) + var(--space-2));
  }

  &--compact &__project-pill,
  &--compact &__account-pill {
    padding-right: var(--space-8);
  }

  &__window-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 46px;
    height: 44px;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--login-text-secondary);
    cursor: pointer;

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }

    &:hover {
      background: var(--surface-hover);
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }

    &--close {
      color: var(--login-text-primary);
    }

    &--close:hover {
      background: var(--login-accent);
      color: var(--text-on-accent);
    }
  }
}
</style>
