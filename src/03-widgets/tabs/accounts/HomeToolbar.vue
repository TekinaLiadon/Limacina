<script setup lang="ts">
import { computed } from 'vue'

import {
  generateIdenticon,
  projectCoverUrl,
  playersLabel,
  type ReadinessRingNode,
  type ServerStatus,
} from '@/06-shared'

interface ModsNodeView {
  state: ReadinessRingNode['state']
  reason?: string
}

const props = withDefaults(defineProps<{
  projectName: string
  serverStatus: ServerStatus | null
  modsNode?: ModsNodeView | null
  accountName?: string
  isRefreshing?: boolean
  serverOffline?: boolean
  isSingleProfile?: boolean
}>(), {
  modsNode: null,
  accountName: '',
  isRefreshing: false,
  serverOffline: false,
  isSingleProfile: false,
})

const emit = defineEmits<{
  refresh: []
  'add-profile': []
  'readiness-action': [nodeId: 'mods']
  'open-project': [rect: DOMRect]
  'open-account': [rect: DOMRect]
}>()

const hasAccount = computed((): boolean => props.accountName.trim() !== '')
const accountIdenticon = computed((): string =>
  hasAccount.value ? generateIdenticon(props.accountName) : '',
)

const serverTitle = computed((): string => {
  if (props.isSingleProfile) return 'Офлайн профиль'
  return props.serverOffline ? 'Сервер недоступен' : 'Сервер онлайн'
})

const serverTitleClass = computed((): Record<string, boolean> => ({
  'home-toolbar__status--error': props.serverOffline && !props.isSingleProfile,
}))

const serverText = computed((): string => {
  if (props.isSingleProfile || props.serverOffline || props.serverStatus === null) return ''
  return playersLabel(props.serverStatus.online)
})

const hasModsAction = computed((): boolean =>
  props.modsNode !== null &&
  (props.modsNode.state === 'not_ready' || props.modsNode.state === 'error'),
)

const modsActionLabel = computed((): string =>
  props.modsNode?.reason ? `Проверить файлы: ${props.modsNode.reason}` : 'Проверить файлы',
)

const openMenu = (event: MouseEvent, name: 'open-project' | 'open-account'): void => {
  const target = event.currentTarget
  if (!(target instanceof HTMLElement)) return
  if (name === 'open-project') {
    emit('open-project', target.getBoundingClientRect())
    return
  }
  emit('open-account', target.getBoundingClientRect())
}
</script>

<template>
  <section class="home-toolbar" aria-label="Профиль, аккаунт и сервер">
    <div class="home-toolbar__group">
      <button
        type="button"
        class="home-toolbar__switch home-toolbar__switch--project"
        :aria-label="`Сменить профиль: ${props.projectName}`"
        @click="openMenu($event, 'open-project')"
      >
        <img class="home-toolbar__cover" :src="projectCoverUrl" alt="" aria-hidden="true">
        <span class="home-toolbar__name">{{ props.projectName }}</span>
        <svg class="home-toolbar__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M5.5 8.5L18.5 8.5" />
          <path d="M15.5 5L19 8.5L15.5 12" />
          <path d="M18.5 15.5L5.5 15.5" />
          <path d="M8.5 12L5 15.5L8.5 19" />
        </svg>
      </button>
      <button
        type="button"
        class="home-toolbar__add"
        aria-label="Добавить профиль"
        @click="emit('add-profile')"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
          <path d="M12 6v12M6 12h12" />
        </svg>
      </button>
    </div>

    <div class="home-toolbar__group">
      <button
        type="button"
        class="home-toolbar__switch home-toolbar__switch--account"
        :aria-label="hasAccount ? `Сменить аккаунт: ${props.accountName}` : 'Сменить аккаунт'"
        @click="openMenu($event, 'open-account')"
      >
        <img v-if="hasAccount" class="home-toolbar__avatar" :src="accountIdenticon" alt="" aria-hidden="true">
        <span v-else class="home-toolbar__account-cap" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
            <path d="M5.5 20C5.5 15.8 8.2 13.8 12 13.8C15.8 13.8 18.5 15.8 18.5 20" />
            <circle cx="12" cy="8" r="3.6" />
          </svg>
        </span>
        <span class="home-toolbar__name">{{ hasAccount ? props.accountName : 'Не выбран' }}</span>
        <svg class="home-toolbar__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M5.5 8.5L18.5 8.5" />
          <path d="M15.5 5L19 8.5L15.5 12" />
          <path d="M18.5 15.5L5.5 15.5" />
          <path d="M8.5 12L5 15.5L8.5 19" />
        </svg>
      </button>
    </div>

    <div class="home-toolbar__status" :class="serverTitleClass" role="status">
      <span class="home-toolbar__status-dot" aria-hidden="true" />
      <span class="home-toolbar__status-title">{{ serverTitle }}</span>
      <span v-if="serverText" class="home-toolbar__players">{{ serverText }}</span>
      <button
        type="button"
        class="home-toolbar__refresh"
        aria-label="Обновить статус сервера"
        :aria-busy="props.isRefreshing ? 'true' : undefined"
        :disabled="props.isRefreshing"
        @click="emit('refresh')"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M20 12a8 8 0 1 1-2.34-5.66" />
          <path d="M20 4v5h-5" />
        </svg>
      </button>
      <button
        v-if="hasModsAction"
        type="button"
        class="home-toolbar__mods-action"
        :aria-label="modsActionLabel"
        @click="emit('readiness-action', 'mods')"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
        </svg>
        <span class="home-toolbar__mods-action-label">Проверить файлы</span>
      </button>
    </div>
  </section>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';

.home-toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  width: 100%;
  min-width: 0;
  min-height: var(--control-height-sm);

  &__group {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    flex: 0 1 auto;
    min-width: 0;
  }

  &__switch,
  &__add,
  &__refresh,
  &__mods-action {
    font-family: inherit;
    cursor: pointer;

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }
  }

  &__switch {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    flex: 1 1 auto;
    min-width: 0;
    max-width: 220px;
    height: var(--control-height-sm);
    padding: 0 var(--space-8) 0 var(--space-4);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-pill);
    background: var(--surface-card);
    color: var(--login-text-primary);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    text-align: left;

    &:hover {
      background: var(--surface-hover);
    }
  }

  &__cover,
  &__avatar {
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
    flex-shrink: 0;
    border-radius: var(--radius-badge);
    object-fit: cover;
  }

  &__avatar {
    image-rendering: pixelated;
  }

  &__account-cap {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
    flex-shrink: 0;
    border-radius: var(--radius-badge);
    background: var(--surface-light);
    color: var(--login-text-secondary);

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__name {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    font-weight: var(--weight-medium);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__icon {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__add {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--control-height-sm);
    height: var(--control-height-sm);
    flex-shrink: 0;
    padding: 0;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-circle);
    background: var(--surface-card);
    color: var(--accent-text);

    &:hover {
      background: var(--surface-hover);
    }

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__status {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-8);
    flex: 1 1 auto;
    min-width: 0;
    margin-left: auto;
    color: var(--login-text-secondary);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);

    &--error {
      color: var(--error);
    }
  }

  &__status-dot {
    width: var(--indicator-dot-size);
    height: var(--indicator-dot-size);
    flex-shrink: 0;
    border-radius: var(--radius-circle);
    background: var(--success);
  }

  &__status--error &__status-dot {
    background: var(--error);
  }

  &__status-title {
    flex-shrink: 0;
    white-space: nowrap;
  }

  &__players {
    min-width: 0;
    overflow: hidden;
    color: var(--login-text-muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__refresh {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--control-height-sm);
    height: var(--control-height-sm);
    flex-shrink: 0;
    padding: 0;
    border: none;
    border-radius: var(--radius-circle);
    background: transparent;
    color: var(--login-text-secondary);

    &:hover {
      background: var(--surface-hover);
    }

    &:disabled {
      opacity: 0.5;
      cursor: progress;
    }

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__mods-action {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    flex-shrink: 0;
    height: var(--control-height-sm);
    padding: 0 var(--space-8);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-input);
    background: var(--surface-input);
    color: var(--login-text-primary);
    font-size: var(--text-caption);
    white-space: nowrap;

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
      flex-shrink: 0;
    }
  }

  @include breakpoints.media-under-sm {
    &__players {
      display: none;
    }

    &__mods-action-label {
      display: none;
    }

    &__mods-action {
      width: var(--control-height-sm);
      padding: 0;
      justify-content: center;
    }
  }
}
</style>
