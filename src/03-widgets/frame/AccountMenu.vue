<script setup lang="ts">
import { computed, ref } from 'vue'
import { Icon, IconButton, NavRow, generateIdenticon } from '@/06-shared'
import ShellMenu from './ShellMenu.vue'

const props = defineProps<{
  accounts: string[]
  selected: string
}>()

const emit = defineEmits<{
  'open-account': [account: string]
  'delete-account': [account: string]
  'enter-new': []
}>()

const hoveredAccount = ref<string>('')
const isKeyboardNav = ref<boolean>(false)
const shellMenuRef = ref<InstanceType<typeof ShellMenu> | null>(null)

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

const deleteActive = (index: number): void => {
  const account = props.accounts[index]
  if (account === undefined || isCurrent(account)) return
  deleteAccount(account)
}

const hoverAccount = (account: string, index: number, setActiveIndex: (index: number) => void): void => {
  isKeyboardNav.value = false
  hoveredAccount.value = account
  setActiveIndex(index)
}

const leaveAccount = (): void => {
  hoveredAccount.value = ''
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
    class="account-menu"
    label="Аккаунт"
    :row-count="rowCount"
    deletable
    @confirm="confirmRow"
    @remove="deleteActive"
    @navigate="isKeyboardNav = true"
  >
    <template #default="{ menuId, activeIndex, setActiveIndex }">
      <NavRow
        v-for="(account, index) in accounts"
        :id="`${menuId}-row-${index}`"
        :key="account"
        role="menuitem"
        class="account-menu__item"
        :class="{
          'account-menu__item--current': isCurrent(account),
          'account-menu__item--active': index === activeIndex,
        }"
        :label="account"
        :active="isCurrent(account)"
        tabindex="-1"
        @select="openAccount(account)"
        @mouseenter="hoverAccount(account, index, setActiveIndex)"
        @mouseleave="leaveAccount"
      >
        <template #leading>
          <img class="account-menu__identicon" :src="identiconOf(account)" alt="" aria-hidden="true">
        </template>
        <template #trailing>
          <span v-if="isCurrent(account)" class="account-menu__check" aria-hidden="true">
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
              <path d="M3 8.5 6.5 12 13 4.5" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </span>
          <span
            v-else-if="hoveredAccount === account || (isKeyboardNav && activeIndex === index)"
            class="account-menu__basket-wrap"
            @click.stop
          >
            <IconButton
              class="account-menu__basket"
              :label="`Удалить аккаунт ${account}`"
              icon="trash"
              :size="24"
              @click="deleteAccount(account)"
            />
          </span>
        </template>
      </NavRow>

      <NavRow
        :id="`${menuId}-row-${accounts.length}`"
        role="menuitem"
        class="account-menu__item account-menu__item--new"
        :class="{ 'account-menu__item--active': activeIndex === accounts.length }"
        label="Ввести новый"
        aria-label="Ввести новый аккаунт"
        tabindex="-1"
        @select="enterNew"
      >
        <template #leading>
          <span class="account-menu__capsule" aria-hidden="true">
            <Icon type="plus" />
          </span>
        </template>
      </NavRow>
    </template>
  </ShellMenu>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.account-menu {
  &__item {
    &--active.nav-row {
      background: var(--surface-hover);
    }

    &--current.nav-row {
      background: var(--accent-active-bg);
      border-radius: var(--radius-badge);
      color: var(--login-text-primary);
    }
  }

  &__identicon {
    @include mixins.box(var(--menu-action-size), var(--radius-badge));

    image-rendering: pixelated;
  }

  &__capsule {
    @include mixins.box(var(--menu-action-size));

    background: var(--accent-subtle);
    color: var(--accent-text);

    svg {
      width: var(--icon-size-sm);
      height: var(--icon-size-sm);
    }
  }

  &__check {
    @include mixins.shell-menu-check;
  }

  &__basket.icon-button {
    color: var(--delete-text);

    &:hover:not(:disabled) {
      color: var(--delete-text);
    }
  }
}
</style>
