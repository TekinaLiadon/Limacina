<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { Icon, Tooltip, useEscape, type IconType } from '@/06-shared'

interface BottomBarTab {
  key: string
  label: string
  icon: IconType
  active: boolean
  badgeCount: number
}

interface BottomBarSettingsItem {
  key: string
  label: string
  routeName: string
  isAvailable: boolean
  reason: string
  active?: boolean
}

const props = defineProps<{
  items: BottomBarTab[]
  settingsItems: BottomBarSettingsItem[]
  labels: boolean
  menuOpen: boolean
}>()

const emit = defineEmits<{
  select: [key: string]
  'select-settings': [routeName: string]
  'toggle-menu': [open: boolean]
}>()

const SETTINGS_TAB_KEY = 'settings'

const rootRef = ref<HTMLElement | null>(null)

const handleTab = (tab: BottomBarTab): void => {
  if (tab.key === SETTINGS_TAB_KEY) {
    emit('toggle-menu', !props.menuOpen)
    return
  }
  if (props.menuOpen) closeMenu()
  emit('select', tab.key)
}

const selectSection = (section: BottomBarSettingsItem): void => {
  if (!section.isAvailable) return
  emit('select-settings', section.routeName)
}

const sectionIcon = (key: string): string => key.replace(/^settings-/, '')

const closeMenu = (): void => {
  emit('toggle-menu', false)
}

const focusSettingsTab = (): void => {
  rootRef.value?.querySelector<HTMLButtonElement>('.bottom-bar__slot--settings .bottom-bar__tab')?.focus()
}

const focusFirstAvailableSection = (): void => {
  rootRef.value?.querySelector<HTMLButtonElement>('.bottom-bar__menu-row:not([aria-disabled="true"])')?.focus()
}

const handleMenuEscape = (): void => {
  closeMenu()
  void nextTick(focusSettingsTab)
}

const handleDocumentClick = (event: MouseEvent): void => {
  const root = rootRef.value
  if (root !== null && event.target instanceof Node && root.contains(event.target)) return
  closeMenu()
}

useEscape((): boolean => props.menuOpen, handleMenuEscape)

watch(
  (): boolean => props.menuOpen,
  (open: boolean): void => {
    document.removeEventListener('click', handleDocumentClick)
    if (!open) return
    document.addEventListener('click', handleDocumentClick)
    void nextTick(focusFirstAvailableSection)
  },
  { immediate: true },
)

onBeforeUnmount((): void => {
  document.removeEventListener('click', handleDocumentClick)
})
</script>

<template>
  <nav
    ref="rootRef"
    class="bottom-bar"
    :class="{ 'bottom-bar--compact': !labels }"
    aria-label="Главная навигация"
  >
    <div class="bottom-bar__tabs">
      <div
        v-for="item in items"
        :key="item.key"
        class="bottom-bar__slot"
        :class="{ 'bottom-bar__slot--settings': item.key === SETTINGS_TAB_KEY }"
      >
        <button
          type="button"
          class="bottom-bar__tab"
          :class="{ 'bottom-bar__tab--active': item.active }"
          :aria-label="item.label"
          :aria-current="item.active ? 'page' : undefined"
          :aria-haspopup="item.key === SETTINGS_TAB_KEY ? 'menu' : undefined"
          :aria-expanded="item.key === SETTINGS_TAB_KEY ? menuOpen : undefined"
          @click="handleTab(item)"
        >
          <span class="bottom-bar__cap">
            <Icon class="bottom-bar__icon" :type="item.icon" />
          </span>
          <span v-if="labels" class="bottom-bar__label">{{ item.label }}</span>
          <span v-if="item.badgeCount > 0" class="bottom-bar__badge">{{ item.badgeCount }}</span>
        </button>

        <div
          v-if="item.key === SETTINGS_TAB_KEY && menuOpen"
          class="bottom-bar__menu"
          role="menu"
          aria-label="Меню настроек"
        >
          <button
            v-for="section in settingsItems"
            :key="section.key"
            type="button"
            class="bottom-bar__menu-row"
            :class="{ 'bottom-bar__menu-row--selected': section.active }"
            role="menuitem"
            :aria-current="section.active ? 'page' : undefined"
            :aria-disabled="section.isAvailable ? undefined : 'true'"
            :tabindex="section.isAvailable ? undefined : -1"
            @click="selectSection(section)"
          >
            <Tooltip :content="section.reason" :disabled="section.isAvailable">
              <span class="bottom-bar__menu-cap" aria-hidden="true">
                <svg v-if="sectionIcon(section.key) === 'launcher'" class="bottom-bar__menu-glyph" data-icon="rocket" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <path class="bottom-bar__menu-shape" d="M12 2.5C15 5.5 16.5 9.5 15.5 13.5L8.5 13.5C7.5 9.5 9 5.5 12 2.5Z" />
                  <path d="M8.5 13.5L6 17.5L9.5 16.5" />
                  <path d="M15.5 13.5L18 17.5L14.5 16.5" />
                  <path d="M12 16.5V21" />
                  <circle cx="12" cy="8" r="1.7" />
                </svg>
                <svg v-else-if="sectionIcon(section.key) === 'project'" class="bottom-bar__menu-glyph" data-icon="folder" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <path class="bottom-bar__menu-shape" d="M3.5 7L9 5.5L11 8.5L18.5 8.5C19.6 8.5 20.5 9.4 20.5 10.5L20.5 17C20.5 18.1 19.6 19 18.5 19L5.5 19C4.4 19 3.5 18.1 3.5 17L3.5 7Z" />
                </svg>
                <svg v-else-if="sectionIcon(section.key) === 'game'" class="bottom-bar__menu-glyph" data-icon="gamepad" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <path class="bottom-bar__menu-shape" d="M7.5 8L16.5 8C19.3 8 21 10.2 21 13C21 15.5 19.6 17 17.8 17C16.6 17 15.8 16.3 15.1 15.3L14.3 14.2L9.7 14.2L8.9 15.3C8.2 16.3 7.4 17 6.2 17C4.4 17 3 15.5 3 13C3 10.2 4.7 8 7.5 8Z" />
                  <path d="M7.5 10.8V14.8" />
                  <path d="M5.5 12.8H9.5" />
                  <circle cx="15.6" cy="11.6" r="1.1" />
                  <circle cx="18" cy="13.8" r="1.1" />
                </svg>
                <svg v-else-if="sectionIcon(section.key) === 'skin'" class="bottom-bar__menu-glyph" data-icon="shirt" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <path class="bottom-bar__menu-shape" d="M8 4.5L4 7.5L6 10.8L8.2 9.6L8.2 19.5L15.8 19.5L15.8 9.6L18 10.8L20 7.5L16 4.5C15 6 13.6 6.7 12 6.7C10.4 6.7 9 6 8 4.5Z" />
                </svg>
                <svg v-else-if="sectionIcon(section.key) === 'account'" class="bottom-bar__menu-glyph" data-icon="person" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M5.5 20C5.5 15.8 8.2 13.8 12 13.8C15.8 13.8 18.5 15.8 18.5 20" />
                  <circle cx="12" cy="8" r="3.6" />
                </svg>
              </span>
              <span class="bottom-bar__menu-label">{{ section.label }}</span>
            </Tooltip>
          </button>
        </div>
      </div>
    </div>
  </nav>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.bottom-bar {
  --bottom-bar-height: 64px;
  --bottom-bar-tab-width: 132px;
  --bottom-bar-cap-top: 10px;
  --bottom-bar-cap-radius: 9px;
  --bottom-bar-menu-width: 228px;
  --bottom-bar-menu-label-offset: 56px;

  position: relative;
  display: flex;
  align-items: center;
  height: var(--bottom-bar-height);
  background: var(--app-bg);

  &::before {
    @include mixins.nav-bar-line(var(--border-subtle));
  }

  &--compact {
    --bottom-bar-height: 52px;
    --bottom-bar-tab-width: 84px;
  }

  &__tabs {
    display: flex;
    justify-content: center;
    gap: var(--space-4);
    width: 100%;
    height: 100%;
  }

  &__slot {
    position: relative;
    display: flex;
    width: var(--bottom-bar-tab-width);
    min-width: 84px;
    height: 100%;
  }

  &__tab {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
    height: 100%;
    padding: var(--bottom-bar-cap-top) 0 0;
    border: none;
    background: transparent;
    color: var(--login-text-secondary);
    font-family: inherit;
    cursor: pointer;

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }

    &--active {
      @include mixins.nav-bar-tab(var(--login-bg-form));

      z-index: 1;
      color: var(--login-text-primary);

      &::before,
      &::after {
        position: absolute;
        top: 0;
      }

      &::before {
        @include mixins.nav-fillet-bottom(left);
      }

      &::after {
        @include mixins.nav-fillet-bottom(right);
      }

      .bottom-bar__cap {
        background: var(--login-accent);
        color: var(--text-on-accent);
      }
    }
  }

  &--compact &__tab {
    justify-content: center;
    padding-top: 0;
  }

  &__cap {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--nav-cap-size);
    height: var(--nav-cap-size);
    flex-shrink: 0;
    border-radius: var(--bottom-bar-cap-radius);
    background: var(--surface-light);
    transition: background-color var(--duration-base) var(--ease-out), color var(--duration-base) var(--ease-out);
  }

  &__icon {
    width: var(--icon-size);
    height: var(--icon-size);
  }

  &__label {
    margin-top: var(--space-4);
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: inherit;
  }

  &__badge {
    @include mixins.badge-count($tone: fill);

    position: absolute;
    top: calc(var(--bottom-bar-cap-top) + var(--space-2));
    left: calc(50% + var(--space-8));
    font-weight: var(--weight-medium);
    box-shadow: 0 0 0 2px var(--app-bg);
  }

  &__menu {
    position: absolute;
    bottom: calc(100% + var(--space-8));
    left: -10px;
    z-index: var(--z-dropdown);
    display: flex;
    flex-direction: column;
    width: var(--bottom-bar-menu-width);
    padding: var(--space-4);
    border-radius: var(--radius-card);
    background: var(--surface-card);
    box-shadow: inset 0 0 0 1px var(--border-subtle), var(--elevation-raised);
  }

  &__menu-row {
    display: flex;
    align-items: center;
    width: 100%;
    height: var(--nav-row-height);
    padding: 0 var(--space-12);
    border: none;
    border-radius: var(--radius-badge);
    background: transparent;
    color: var(--login-text-secondary);
    font-family: inherit;
    font-size: var(--text-button);
    text-align: left;
    cursor: pointer;

    &:hover {
      background: var(--surface-hover);
      color: var(--login-text-primary);
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
    }

    &--selected {
      background: var(--accent-active-bg);
      color: var(--login-text-primary);

      .bottom-bar__menu-cap {
        background: var(--login-accent);
        color: var(--text-on-accent);
        box-shadow: var(--elevation-highlight), var(--elevation-small);

        .bottom-bar__menu-shape {
          fill: none;
        }

        circle {
          fill: currentcolor;
          stroke: currentcolor;
        }
      }
    }

    &[aria-disabled='true'] {
      color: var(--login-text-muted);
      cursor: default;
    }
  }

  &__menu-cap {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--nav-cap-size);
    height: var(--nav-cap-size);
    flex-shrink: 0;
    border-radius: var(--radius-card);
    background: var(--surface-light);
    color: var(--login-text-secondary);

    svg {
      width: var(--icon-size);
      height: var(--icon-size);
    }

    .bottom-bar__menu-shape,
    circle {
      fill: var(--accent-icon-fill);
    }
  }

  &__menu-label {
    margin-left: calc(var(--bottom-bar-menu-label-offset) - var(--nav-cap-size) - var(--space-12));
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
}
</style>
