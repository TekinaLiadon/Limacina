<script setup lang="ts">
import { computed } from 'vue'
import { useAccountsStore } from '@/05-entities'
import { Icon, NavRow, eventRect, projectCoverUrl } from '@/06-shared'
import type { ActiveNavigationItem } from '@/04-features'

const props = defineProps<{
  items: ActiveNavigationItem[]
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

const accountsStore = useAccountsStore()

const hasAccount = computed((): boolean => props.accountName.trim() !== '')
const identicon = computed((): string => accountsStore.currentIdenticon)

const projectLabel = computed((): string =>
  [props.project, props.projectVersion].filter((part) => part !== '').join(' '))

const accountLabel = computed((): string =>
  hasAccount.value ? props.accountName : 'Нет активного аккаунта')

const nestedIndexes = computed((): number[] =>
  props.items
    .map((item, index) => (item.kind === 'nested' ? index : -1))
    .filter((index) => index >= 0))

const rowClasses = (item: ActiveNavigationItem, index: number): Record<string, boolean> => ({
  'spine__row--main': item.kind === 'main',
  'spine__row--nested': item.kind === 'nested',
  'spine__row--nested-first': index === nestedIndexes.value[0],
  'spine__row--nested-last': index === nestedIndexes.value[nestedIndexes.value.length - 1],
  'spine__row--after-nested': props.items[index - 1]?.kind === 'nested' && item.kind !== 'nested',
  'spine__row--active': item.active,
})

const handleAccountClick = (event: MouseEvent): void => {
  const rect = eventRect(event)
  if (rect !== null) emit('open-account', rect)
}
</script>

<template>
  <nav
    class="spine"
    :class="{ 'spine--tight': projectDisplay === 'key' }"
    aria-label="Главная навигация"
  >
    <div class="spine__nav">
      <template v-for="(item, index) in props.items" :key="item.key">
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
      v-if="props.project"
      class="spine__project"
      :class="{ 'spine__project--key': props.projectDisplay === 'key' }"
    >
      <button
        v-if="props.projectDisplay === 'tile'"
        type="button"
        class="spine__project-tile"
        :aria-label="projectLabel"
        @click="emit('open-project')"
      >
        <img class="spine__project-cover" :src="projectCoverUrl" alt="" aria-hidden="true">
        <span class="spine__project-scrim" aria-hidden="true" />
        <span class="spine__project-name">{{ props.project }}</span>
        <span class="spine__project-version">{{ props.projectVersion }}</span>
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
          <span class="spine__project-name">{{ props.project }}</span>
          <span class="spine__project-version">{{ props.projectVersion }}</span>
        </span>
        <Icon class="spine__project-key-icon" type="chevron-down" />
      </button>
    </div>

    <button
      type="button"
      class="spine__account"
      :aria-label="accountLabel"
      @click="handleAccountClick"
    >
      <img v-if="hasAccount" class="identicon" :src="identicon" alt="">
      <span v-else class="spine__account-cap" aria-hidden="true">
        <Icon type="user" data-icon="person" />
      </span>
      <span class="spine__account-text">
        <span class="spine__account-name">{{ hasAccount ? props.accountName : 'Не выбрано' }}</span>
        <span v-if="!hasAccount" class="spine__account-caption">Нет активного аккаунта</span>
      </span>
      <Icon
        v-if="hasAccount"
        class="spine__account-icon"
        type="swap"
        data-icon="swap"
      />
      <Icon
        v-else
        class="spine__account-icon"
        type="chevron-down"
        data-icon="chevron"
      />
    </button>
  </nav>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.spine {
  --spine-project-tile-height: 136px;
  --spine-project-gap: 30px;
  --spine-nav-padding-top: var(--space-20);
  --spine-group-title-height: var(--icon-size);
  --spine-group-title-margin-top: var(--space-12);
  --spine-after-nested-gap: calc(var(--space-12) + var(--space-2));

  position: relative;
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  width: var(--sidebar-width);
  height: 100%;
  padding-bottom: var(--space-16);
  background: var(--app-bg);
  box-shadow: calc(var(--space-16) + var(--space-2)) 0 calc(var(--space-16) + var(--space-2)) calc(var(--space-12) * -1) var(--border-strong);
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
    --spine-nav-padding-top: var(--space-12);
    --spine-group-title-height: var(--space-20);
    --spine-group-title-margin-top: var(--space-4);
    --spine-after-nested-gap: var(--space-8);
  }

  &__nav {
    @include mixins.scroll-area;

    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-4);
    padding-top: var(--spine-nav-padding-top);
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
      margin-top: var(--spine-after-nested-gap);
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
    @include mixins.text(body-sm, muted, left);

    height: var(--spine-group-title-height);
    margin-top: var(--spine-group-title-margin-top);
    padding-left: calc(var(--space-24) + var(--space-2));
    font-weight: var(--weight-semibold);
  }

  &__project {
    flex-shrink: 0;
    width: var(--project-card-width);
    margin: 0 var(--space-12) var(--spine-project-gap);

    &--key {
      margin-bottom: var(--space-12);
    }
  }

  &__project-tile {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: var(--space-4);
    width: var(--project-card-width);
    height: var(--spine-project-tile-height);
    padding: var(--space-12);
    overflow: hidden;
    border-radius: var(--radius-card-lg);
    background: var(--surface-card);
    box-shadow: var(--elevation-card);
    color: var(--project-cover-text);
    text-align: left;
    cursor: pointer;
    transition: box-shadow var(--duration-fast) var(--ease-out);

    &:active {
      box-shadow: var(--elevation-card), var(--ring-accent);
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

  &__project-key,
  &__account {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-8);
    flex-shrink: 0;
    width: var(--project-card-width);
    height: var(--project-card-height);
    padding: 0 var(--space-12) 0 var(--space-8);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-card-lg);
    background: var(--surface-card);
    box-shadow: var(--elevation-card);
    color: var(--login-text-primary);
    text-align: left;
    cursor: pointer;
  }

  &__account {
    @include mixins.interactive($disabled: false);

    margin: 0 var(--space-12);

    .identicon {
      @include mixins.box(var(--avatar-size-sm), var(--radius-card), false);

      display: block;
    }
  }

  &__project-key-cover {
    @include mixins.box(var(--project-key-cover-size), var(--radius-badge), false);

    display: block;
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
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
    flex-shrink: 0;
    color: var(--login-text-muted);
  }

  &__project-name {
    @include mixins.text(title, primary);
    @include mixins.truncate;

    position: relative;
    z-index: 2;
  }

  &__project-tile &__project-name {
    color: var(--project-cover-text);
  }

  &__project-key &__project-name {
    @include mixins.text(body-sm, primary);

    font-weight: var(--weight-semibold);
  }

  &__project-version {
    @include mixins.text(caption, muted);
    @include mixins.truncate;

    position: relative;
    z-index: 2;
  }

  &__project-tile &__project-version {
    color: var(--project-cover-text-muted);
  }

  &__account-cap {
    @include mixins.box(var(--avatar-size-sm), var(--radius-card));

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
    @include mixins.text(body-sm, primary);
    @include mixins.truncate;

    font-weight: var(--weight-semibold);
  }

  &__account-caption {
    @include mixins.text(caption, muted);
    @include mixins.truncate;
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
