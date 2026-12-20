<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { generateIdenticon, useListboxNavigation } from '@/06-shared'

const props = defineProps<{
  accounts: string[]
  selected: string
  direction: 'up' | 'down'
}>()

const emit = defineEmits<{
  'open-account': [account: string]
  'delete-account': [account: string]
  'enter-new': []
}>()

const hoveredAccount = ref<string>('')
const isKeyboardNav = ref<boolean>(false)
const panelRef = ref<HTMLElement | null>(null)
const menuId = useId()

const currentAccount = computed((): string =>
  props.accounts.includes(props.selected) ? props.selected : '',
)

const rowCount = computed((): number => props.accounts.length + 1)

const isCurrent = (account: string): boolean => account === currentAccount.value

const identiconOf = (account: string): string => generateIdenticon(account)

const openAccount = (account: string): void => {
  emit('open-account', account)
}

const deleteAccount = (account: string): void => {
  emit('delete-account', account)
}

const enterNew = (): void => {
  emit('enter-new')
}

const confirmRow = (index: number): void => {
  const account = props.accounts[index]
  if (account === undefined) {
    enterNew()
    return
  }
  openAccount(account)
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

const deleteActive = (): void => {
  const account = props.accounts[activeIndex.value]
  if (account === undefined || isCurrent(account)) return
  deleteAccount(account)
}

const handleMenuKeydown = (event: KeyboardEvent): void => {
  if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    deleteActive()
    return
  }
  const action = menuActions[event.key]
  if (!action) return
  event.preventDefault()
  isKeyboardNav.value = true
  action()
}

const hoverAccount = (account: string, index: number): void => {
  isKeyboardNav.value = false
  hoveredAccount.value = account
  activeIndex.value = index
}

const leaveAccount = (): void => {
  hoveredAccount.value = ''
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
    class="account-menu"
    :class="`account-menu--${direction}`"
    role="menu"
    aria-label="Аккаунт"
    tabindex="0"
    :aria-activedescendant="`${menuId}-row-${activeIndex}`"
    @keydown="handleMenuKeydown"
  >
    <div
      v-for="(account, index) in accounts"
      :id="`${menuId}-row-${index}`"
      :key="account"
      role="menuitem"
      class="account-menu__item"
      :class="{
        'account-menu__item--current': isCurrent(account),
        'account-menu__item--active': index === activeIndex,
      }"
      :aria-current="isCurrent(account) ? 'true' : undefined"
      tabindex="-1"
      @click="openAccount(account)"
      @mouseenter="hoverAccount(account, index)"
      @mouseleave="leaveAccount"
    >
      <img class="account-menu__identicon" :src="identiconOf(account)" alt="" aria-hidden="true">
      <span class="account-menu__label">{{ account }}</span>

      <span v-if="isCurrent(account)" class="account-menu__check" aria-hidden="true">
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M3 8.5 6.5 12 13 4.5" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </span>

      <button
        v-else-if="hoveredAccount === account || (isKeyboardNav && activeIndex === index)"
        type="button"
        class="account-menu__basket"
        :aria-label="`Удалить аккаунт ${account}`"
        @click.stop="deleteAccount(account)"
      >
        <svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.4">
          <path d="M3 5h12M7 5V3.5h4V5M4.5 5l.7 9.5h7.6L13.5 5" stroke-linecap="round" stroke-linejoin="round" />
          <path d="M7.5 8v4M10.5 8v4" stroke-linecap="round" />
        </svg>
      </button>
    </div>

    <div
      :id="`${menuId}-row-${accounts.length}`"
      role="menuitem"
      class="account-menu__item account-menu__item--new"
      :class="{ 'account-menu__item--active': activeIndex === accounts.length }"
      aria-label="Ввести новый аккаунт"
      tabindex="-1"
      @click="enterNew"
    >
      <span class="account-menu__capsule" aria-hidden="true">
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M8 3v10M3 8h10" stroke-linecap="round" />
        </svg>
      </span>
      <span class="account-menu__label">Ввести новый</span>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.account-menu {
  @include mixins.menu-panel;

  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 216px;

  &:focus-visible {
    outline: var(--focus-ring);
    outline-offset: var(--focus-ring-offset);
  }

  &--up {
    transform-origin: bottom center;
  }

  &--down {
    transform-origin: top center;
  }

  &__item {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    width: 100%;
    height: 44px;
    padding: 0 var(--space-8);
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

    &--active {
      background: var(--surface-hover);
    }

    &--current {
      background: var(--accent-active-bg);
      border-radius: var(--radius-badge);
      color: var(--login-text-primary);
    }
  }

  &__identicon {
    width: 28px;
    height: 28px;
    flex-shrink: 0;
    border-radius: var(--radius-badge);
    image-rendering: pixelated;
  }

  &__label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__capsule {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    flex-shrink: 0;
    border-radius: var(--radius-circle);
    background: var(--accent-subtle);
    color: var(--accent-text);

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__check {
    display: flex;
    width: 16px;
    height: 16px;
    margin-left: auto;
    flex-shrink: 0;
    color: var(--accent-text);

    svg {
      width: 100%;
      height: 100%;
    }
  }

  &__basket {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    margin-left: auto;
    padding: 0;
    flex-shrink: 0;
    border: none;
    background: transparent;
    color: var(--delete-text);
    cursor: pointer;

    svg {
      width: 100%;
      height: 100%;
    }

    &:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-ring-offset);
      border-radius: var(--radius-badge);
    }
  }
}
</style>
