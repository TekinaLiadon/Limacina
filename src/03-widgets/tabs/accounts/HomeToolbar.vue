<script setup lang="ts">
import { computed } from 'vue'
import {
  generateIdenticon,
  Icon,
  IconButton,
  projectCoverUrl,
  playersLabel,
  type ReadinessRingNode,
  type ServerStatus,
} from '@/06-shared'
import Pill from '@/03-widgets/common/Pill.vue'

const props = withDefaults(defineProps<{
  projectName: string
  serverStatus: ServerStatus | null
  modsNode?: ReadinessRingNode | null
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
      <Pill
        class="home-toolbar__switch home-toolbar__switch--project"
        :label="props.projectName"
        :aria-label="`Сменить профиль: ${props.projectName}`"
        @select="openMenu($event, 'open-project')"
      >
        <template #leading>
          <img class="home-toolbar__cover" :src="projectCoverUrl" alt="" aria-hidden="true">
        </template>
        <template #trailing>
          <Icon type="swap" class="home-toolbar__icon" />
        </template>
      </Pill>
      <IconButton
        class="home-toolbar__add"
        label="Добавить профиль"
        icon="plus"
        @click="emit('add-profile')"
      />
    </div>

    <div class="home-toolbar__group">
      <Pill
        class="home-toolbar__switch home-toolbar__switch--account"
        :label="hasAccount ? props.accountName : 'Не выбран'"
        :aria-label="hasAccount ? `Сменить аккаунт: ${props.accountName}` : 'Сменить аккаунт'"
        @select="openMenu($event, 'open-account')"
      >
        <template #leading>
          <img v-if="hasAccount" class="home-toolbar__avatar" :src="accountIdenticon" alt="" aria-hidden="true">
          <span v-else class="home-toolbar__account-cap" aria-hidden="true">
            <Icon type="user" />
          </span>
        </template>
        <template #trailing>
          <Icon type="swap" class="home-toolbar__icon" />
        </template>
      </Pill>
    </div>

    <div class="home-toolbar__status" :class="serverTitleClass" role="status">
      <span class="home-toolbar__status-dot" aria-hidden="true" />
      <span class="home-toolbar__status-title">{{ serverTitle }}</span>
      <span v-if="serverText" class="home-toolbar__players">{{ serverText }}</span>
      <IconButton
        class="home-toolbar__refresh"
        label="Обновить статус сервера"
        icon="refresh"
        :aria-busy="props.isRefreshing ? 'true' : undefined"
        :disabled="props.isRefreshing"
        @click="emit('refresh')"
      />
      <button
        v-if="hasModsAction"
        type="button"
        class="home-toolbar__mods-action"
        :aria-label="modsActionLabel"
        @click="emit('readiness-action', 'mods')"
      >
        <Icon type="puzzle" class="home-toolbar__mods-icon" />
        <span class="home-toolbar__mods-action-label">Проверить файлы</span>
      </button>
    </div>
  </section>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';
@use '@/01-app/assets/mixins';

.home-toolbar {
  --home-toolbar-switch-max-width: 220px;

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

  &__switch {
    flex: 1 1 auto;
    min-width: 0;
    max-width: var(--home-toolbar-switch-max-width);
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
    @include mixins.box(var(--icon-size-lg), var(--radius-badge));

    background: var(--surface-light);
    color: var(--login-text-secondary);

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__icon {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__status {
    @include mixins.text(caption, secondary);

    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-8);
    flex: 1 1 auto;
    min-width: 0;
    margin-left: auto;

    &--error {
      color: var(--error);
    }
  }

  &__status-dot {
    @include mixins.box(var(--indicator-dot-size));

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
    @include mixins.truncate;

    color: var(--login-text-muted);
  }

  &__mods-action {
    @include mixins.text(caption, primary);
    @include mixins.interactive($disabled: false);

    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    flex-shrink: 0;
    height: var(--control-height-sm);
    padding: 0 var(--space-8);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-input);
    background: var(--surface-input);
    white-space: nowrap;
  }

  &__mods-icon {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
    flex-shrink: 0;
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
