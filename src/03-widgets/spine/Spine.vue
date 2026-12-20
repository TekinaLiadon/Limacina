<script setup lang="ts">
import { computed } from 'vue'
import { NavRow, generateIdenticon, projectCoverUrl, type IconType } from '@/06-shared'


type SpineNavItem = {
  key: string
  label: string
  routeName: string
  icon: IconType
  isAvailable: boolean
  reason: string
  nested: boolean
  kind: 'main' | 'label' | 'nested'
  badgeCount: number
  active: boolean
}

const props = defineProps<{
  items: SpineNavItem[]
  project: string
  projectVersion: string
  accountName: string
  projectDisplay: 'tile' | 'key'
}>()

const emit = defineEmits<{
  select: [routeName: string]
  'open-account': [rect: DOMRect]
  'open-project': []
}>()

const hasAccount = computed((): boolean => props.accountName.trim() !== '')
const identicon = computed((): string => (hasAccount.value ? generateIdenticon(props.accountName) : ''))

const projectLabel = computed((): string =>
  [props.project, props.projectVersion].filter((part) => part !== '').join(' '))

const accountLabel = computed((): string =>
  hasAccount.value ? props.accountName : 'Нет активного аккаунта')

const nestedIndexes = computed((): number[] =>
  props.items
    .map((item, index) => (item.kind === 'nested' ? index : -1))
    .filter((index) => index >= 0))

const rowClasses = (item: SpineNavItem, index: number): Record<string, boolean> => ({
  'spine__row--main': item.kind === 'main',
  'spine__row--nested': item.kind === 'nested',
  'spine__row--nested-first': index === nestedIndexes.value[0],
  'spine__row--nested-last': index === nestedIndexes.value[nestedIndexes.value.length - 1],
  'spine__row--after-nested': props.items[index - 1]?.kind === 'nested' && item.kind !== 'nested',
  'spine__row--active': item.active,
})

const handleAccountClick = (event: MouseEvent): void => {
  const target = event.currentTarget
  if (target instanceof HTMLElement) emit('open-account', target.getBoundingClientRect())
}
</script>

<template>
  <nav
    class="spine"
    :class="{ 'spine--tight': projectDisplay === 'key' }"
    aria-label="Главная навигация"
  >
    <div class="spine__nav">
      <template v-for="(item, index) in items" :key="item.key">
        <div v-if="item.kind === 'label'" class="spine__group-title">{{ item.label }}</div>
        <div v-else class="spine__row" :class="rowClasses(item, index)">
          <span v-if="item.active" class="spine__active" aria-hidden="true">
            <span class="spine__active-fillet spine__active-fillet--top" />
            <span class="spine__active-fillet spine__active-fillet--bottom" />
          </span>
          <NavRow
            :label="item.label"
            :icon="item.icon"
            :active="item.active"
            :nested="item.kind === 'nested'"
            :badge-count="item.badgeCount"
            :locked="!item.isAvailable"
            :lock-reason="item.reason"
            @select="emit('select', item.routeName)"
          />
        </div>
      </template>
    </div>

    <div
      v-if="project"
      class="spine__project"
      :class="{ 'spine__project--key': projectDisplay === 'key' }"
    >
      <button
        v-if="projectDisplay === 'tile'"
        type="button"
        class="spine__project-tile"
        :aria-label="projectLabel"
        @click="emit('open-project')"
      >
        <img class="spine__project-cover" :src="projectCoverUrl" alt="" aria-hidden="true">
        <span class="spine__project-scrim" aria-hidden="true" />
        <span class="spine__project-name">{{ project }}</span>
        <span class="spine__project-version">{{ projectVersion }}</span>
      </button>
      <button
        v-else
        type="button"
        class="spine__project-key"
        :aria-label="projectLabel"
        @click="emit('open-project')"
      >
        <img class="spine__project-key-cover" :src="projectCoverUrl" alt="" aria-hidden="true">
        <span class="spine__project-key-body">
          <span class="spine__project-name">{{ project }}</span>
          <span class="spine__project-version">{{ projectVersion }}</span>
        </span>
        <svg class="spine__project-key-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M7.5 10L12 14.5L16.5 10" />
        </svg>
      </button>
    </div>

    <button
      type="button"
      class="spine__account"
      :aria-label="accountLabel"
      @click="handleAccountClick"
    >
      <img v-if="hasAccount" class="identicon" :src="identicon" alt="" />
      <span v-else class="spine__account-cap" aria-hidden="true">
        <svg :data-icon="'person'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
          <path d="M5.5 20C5.5 15.8 8.2 13.8 12 13.8C15.8 13.8 18.5 15.8 18.5 20" />
          <circle cx="12" cy="8" r="3.6" />
        </svg>
      </span>
      <span class="spine__account-text">
        <span class="spine__account-name">{{ hasAccount ? props.accountName : 'Не выбрано' }}</span>
        <span v-if="!hasAccount" class="spine__account-caption">Нет активного аккаунта</span>
      </span>
      <svg v-if="hasAccount" class="spine__account-icon" :data-icon="'swap'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M5.5 8.5L18.5 8.5" />
        <path d="M15.5 5L19 8.5L15.5 12" />
        <path d="M18.5 15.5L5.5 15.5" />
        <path d="M8.5 12L5 15.5L8.5 19" />
      </svg>
      <svg v-else class="spine__account-icon" :data-icon="'chevron'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M7.5 10L12 14.5L16.5 10" />
      </svg>
    </button>
  </nav>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.spine {
  position: relative;
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  width: var(--sidebar-width);
  height: 100%;
  padding-bottom: var(--space-16);
  background: var(--app-bg);
  box-shadow: 18px 0 18px -12px var(--border-strong);
  overflow: hidden;

  &::after {
    position: absolute;
    z-index: 0;
    top: 0;
    right: 0;
    bottom: 0;
    width: 1px;
    background: var(--border-strong);
    content: '';
  }

  &--tight {
    --nav-row-height: var(--nav-row-height-tight);
    --nav-row-height-nested: var(--nav-row-height-nested-tight);
  }

  &__nav {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-4);
    min-height: 0;
    padding-top: 20px;
    overflow-y: auto;
  }

  &--tight &__nav {
    padding-top: 12px;
  }

  &__row {
    position: relative;
    z-index: 1;
    isolation: isolate;
    display: flex;
    width: 100%;

    &--main {
      min-height: var(--nav-row-height);
    }

    &--nested {
      min-height: var(--nav-row-height-nested);

      &::before {
        @include mixins.nav-spine-line;

        top: 0;
        bottom: calc(var(--space-4) * -1);
      }
    }

    &--nested-first::before {
      top: 50%;
    }

    &--nested-last::before {
      bottom: 50%;
    }

    &--after-nested {
      margin-top: 14px;
    }

    &--active::before {
      @include mixins.nav-spine-tab(10px, var(--login-bg-form));

      position: absolute;
      z-index: -1;
      inset: 0 0 0 14px;
      content: '';
    }

    &--nested.spine__row--active::before {
      @include mixins.nav-spine-tab(8px, var(--login-bg-form));

      inset: 0 0 0 26px;
    }
  }

  &--tight &__row--after-nested {
    margin-top: 8px;
  }

  &__active-fillet {
    position: absolute;
    z-index: -1;
    right: 0;

    &--top {
      @include mixins.nav-fillet-side(top);
    }

    &--bottom {
      @include mixins.nav-fillet-side(bottom);
    }
  }

  &__group-title {
    height: 18px;
    margin-top: 12px;
    padding-left: 26px;
    color: var(--login-text-muted);
    font-size: var(--text-body-sm);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-button);
    letter-spacing: var(--tracking-body);
    text-align: left;
  }

  &--tight &__group-title {
    height: 20px;
    margin-top: 4px;
  }

  &__project {
    flex-shrink: 0;
    width: 216px;
    margin: 0 12px 30px;

    &--key {
      margin-bottom: 12px;
    }
  }

  &__project-tile {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: var(--space-4);
    width: 216px;
    height: 136px;
    padding: var(--space-12);
    overflow: hidden;
    border: none;
    border-radius: var(--radius-card-lg);
    background: var(--surface-card);
    box-shadow: var(--elevation-card);
    color: var(--project-cover-text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: box-shadow var(--duration-fast) var(--ease-out);

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }

    &:active {
      box-shadow: var(--elevation-card), inset 0 0 0 var(--space-2) var(--login-accent);
    }
  }

  &__project-cover {
    position: absolute;
    inset: 0;
    z-index: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }

  &__project-scrim {
    position: absolute;
    inset: 0;
    z-index: 1;
    background: var(--project-cover-scrim);
    pointer-events: none;
  }

  &__project-key {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    width: 216px;
    height: 56px;
    padding: 0 var(--space-12) 0 var(--space-8);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card-lg);
    background: var(--surface-card);
    box-shadow: var(--elevation-card);
    color: var(--login-text-primary);
    font-family: inherit;
    text-align: left;
    cursor: pointer;

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }
  }

  &__project-key-cover {
    display: block;
    width: var(--project-key-cover-size);
    height: var(--project-key-cover-size);
    flex-shrink: 0;
    border-radius: var(--radius-badge);
    object-fit: cover;
  }

  &__project-key-body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  &__project-key-icon {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__project-name {
    position: relative;
    z-index: 2;
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--text-title);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-title);
    letter-spacing: var(--tracking-title);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  &__project-key &__project-name {
    font-family: var(--font-body);
    font-size: var(--text-body-sm);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-body-sm);
    letter-spacing: var(--tracking-body);
  }

  &__project-version {
    position: relative;
    z-index: 2;
    overflow: hidden;
    color: var(--project-cover-text-muted);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  &__project-key &__project-version {
    color: var(--login-text-muted);
  }

  &__account {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-12);
    flex-shrink: 0;
    width: 216px;
    height: 56px;
    margin: 0 12px;
    padding: 0 var(--space-12) 0 calc(var(--space-8) + var(--space-2));
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card-lg);
    background: var(--surface-card);
    box-shadow: var(--elevation-card);
    color: var(--login-text-primary);
    font-family: inherit;
    text-align: left;
    cursor: pointer;

    &:hover {
      background: var(--surface-light);
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }

    .identicon {
      flex-shrink: 0;
      width: var(--avatar-size-sm);
      height: var(--avatar-size-sm);
      border-radius: var(--radius-card);
    }
  }

  &__account-cap {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    width: var(--avatar-size-sm);
    height: var(--avatar-size-sm);
    border-radius: var(--radius-card);
    background: var(--surface-light);
    color: var(--login-text-secondary);

    svg {
      width: var(--icon-size);
      height: var(--icon-size);
    }
  }

  &__account-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  &__account-name {
    overflow: hidden;
    font-size: var(--text-body-sm);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-body-sm);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  &__account-caption {
    overflow: hidden;
    color: var(--login-text-muted);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  &__account-icon {
    position: absolute;
    top: 50%;
    right: var(--space-12);
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
    color: var(--login-text-muted);
    transform: translateY(-50%);
  }
}
</style>
