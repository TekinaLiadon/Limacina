<script setup lang="ts">
import { ref, watch } from 'vue'
import type { DropdownOption } from '@/06-shared/types'
import { useDropdownPanel } from '@/06-shared/utils/useDropdownPanel'
import { useListboxNavigation } from '@/06-shared/utils/useListboxNavigation'
import { randomId } from '@/06-shared/utils/utils'
import ChevronDown from './svg/ChevronDown.vue'
import Check from './svg/Check.vue'

const props = withDefaults(defineProps<{
  options: DropdownOption[]
  title: string
  width?: string | undefined
  maxVisible?: number
  disabled?: boolean
  openUp?: boolean
  invalid?: boolean
  ariaDescribedby?: string
  isSelected?: (value: string) => boolean
  ariaLabelledby?: string
}>(), {
  maxVisible: 3,
  disabled: false,
  openUp: false,
})

const emit = defineEmits<{
  select: [value: string]
}>()

defineSlots<{
  trailing(): unknown
  'trigger-overlay'(): unknown
  'option-leading'(props: { option: DropdownOption }): unknown
}>()

const rootRef = ref<HTMLDivElement | null>(null)
const { shown, openUp, maxHeight, panelRef, toggle, close } = useDropdownPanel(
  rootRef,
  (): boolean => props.disabled,
  (): number => props.maxVisible,
  (): boolean => props.openUp,
)

const listboxId = randomId()
const { activeIndex, resetActive, confirmActive, navigationActions } = useListboxNavigation(
  (): number => props.options.length,
  panelRef,
  (index: number): void => {
    const option = props.options[index]
    if (option) emit('select', option.value)
  },
)

watch(shown, (isShown: boolean): void => {
  if (!isShown) return
  const selectedIndex = props.options.findIndex((option) => props.isSelected?.(option.value) ?? false)
  resetActive(selectedIndex >= 0 ? selectedIndex : 0)
})

const openActions: Record<string, () => void> = {
  ...navigationActions,
  ' ': confirmActive,
  Escape: close,
}

const openingKeys = new Set(['ArrowDown', 'ArrowUp', 'Enter', ' '])

const handleTriggerKeydown = (event: KeyboardEvent): void => {
  if (props.disabled) return
  if (!shown.value && !openingKeys.has(event.key)) return
  const action = shown.value ? openActions[event.key] : toggle
  if (!action) return
  event.preventDefault()
  action()
}

const handleFocusout = (event: FocusEvent): void => {
  if (!shown.value) return
  const { relatedTarget } = event
  if (!(relatedTarget instanceof Node)) return
  if (rootRef.value?.contains(relatedTarget)) return
  close()
}

defineExpose({ close })
</script>

<template>
  <div
    ref="rootRef"
    class="select-base"
    :class="{
      'select-base--shown': shown,
      'select-base--disabled': props.disabled,
      'select-base--invalid': props.invalid,
      'select-base--up': openUp,
    }"
    :style="{ width: props.width }"
    @focusout="handleFocusout"
  >
    <div
      class="select-base__value"
      role="combobox"
      tabindex="0"
      :aria-expanded="shown"
      aria-haspopup="listbox"
      :aria-controls="shown ? listboxId : undefined"
      :aria-labelledby="props.ariaLabelledby"
      :aria-describedby="props.ariaDescribedby"
      :aria-invalid="props.invalid ? 'true' : undefined"
      :aria-activedescendant="shown ? `${listboxId}-opt-${activeIndex}` : undefined"
      :aria-disabled="props.disabled"
      @click="toggle"
      @keydown="handleTriggerKeydown"
    >
      <span class="select-base__title">{{ props.title }}</span>
      <slot name="trailing" />
      <ChevronDown class="select-base__chevron" />
    </div>
    <slot name="trigger-overlay" />
    <div v-if="shown" ref="panelRef" :id="listboxId" class="select-base-options" role="listbox" :aria-label="props.title" :style="{ maxHeight }">
      <div
        v-for="(option, index) in props.options"
        :key="option.value"
        :id="`${listboxId}-opt-${index}`"
        class="select-base-options__item"
        :class="{
          'select-base-options__item--selected': props.isSelected?.(option.value),
          'select-base-options__item--active': shown && index === activeIndex,
        }"
        role="option"
        :aria-selected="props.isSelected?.(option.value) ?? false"
        @mousedown.prevent
        @click="emit('select', option.value)"
        @mousemove="activeIndex = index"
      >
        <slot name="option-leading" :option="option" />
        <img
          v-if="option.img"
          class="select-base-options__img"
          :src="option.img"
          alt=""
        />
        <span class="select-base-options__item-title">{{ option.title }}</span>
        <Check
          v-if="props.isSelected?.(option.value) && !$slots['option-leading']"
          class="select-base-options__check"
        />
      </div>
    </div>
  </div>
</template>

<style lang="scss">
.select-base {
  position: relative;
  cursor: pointer;

  &__value {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-8);
    height: var(--control-height);
    padding: 0 var(--control-padding-x);
    border-radius: var(--radius-input);
    background-color: var(--surface-input);
    box-shadow: 0 0 0 1px var(--border-subtle);
    color: var(--login-text-primary);
    font-size: var(--text-body-sm);
    text-align: left;
    transition: box-shadow var(--duration-base) var(--ease-out), border-radius var(--duration-base) var(--ease-out), background-color var(--duration-base) var(--ease-out);

    &:focus-visible {
      outline: none;
      box-shadow: 0 0 0 1px var(--border-strong);
    }
  }

  &__title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    padding-right: var(--select-base-title-pad, 0);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__chevron {
    flex-shrink: 0;
    width: calc(var(--icon-size-sm) + var(--space-2));
    height: calc(var(--icon-size-sm) + var(--space-2));
    margin-right: var(--space-2);
    color: var(--login-text-muted);
    transition: transform var(--duration-base) var(--ease-out);
  }

  &:not(.select-base--disabled):hover &__value {
    box-shadow: 0 0 0 1px var(--border-strong);
  }

  &.select-base--shown &__value {
    border-radius: var(--radius-input) var(--radius-input) 0 0;
    box-shadow: 0 0 0 1px var(--border-strong);
  }

  &.select-base--shown &__chevron {
    transform: rotate(180deg);
  }

  &.select-base--shown.select-base--up &__value {
    border-radius: 0 0 var(--radius-input) var(--radius-input);
  }

  &.select-base--invalid &__value,
  &.select-base--invalid:not(.select-base--disabled):hover &__value,
  &.select-base--invalid &__value:focus-visible {
    box-shadow: 0 0 0 1px var(--error-border), inset 0 0 0 2px var(--error);
  }

  &--placeholder &__title {
    color: var(--login-text-muted);
  }

  &--disabled {
    cursor: not-allowed;
    opacity: 0.4;
  }
}

.select-base-options {
  position: absolute;
  top: 100%;
  left: 0;
  right: 0;
  z-index: var(--z-dropdown);
  display: flex;
  flex-direction: column;
  padding: var(--space-4) 0;
  overflow-y: auto;
  border-radius: 0 0 var(--radius-input) var(--radius-input);
  background-color: var(--login-bg-form);
  box-shadow: var(--elevation-raised), 0 0 0 1px var(--border-strong);

  &__item {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    height: calc(var(--control-height) - var(--space-4));
    padding: 0 var(--control-padding-x);
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out);

    &:hover {
      background-color: var(--surface-hover);
    }
  }

  &__img {
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
  }

  &__item-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--login-text-secondary);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
  }

  &__item--active {
    background-color: var(--surface-hover);
  }

  &__item--active &__item-title {
    color: var(--login-text-primary);
  }

  &__item--selected &__item-title {
    color: var(--login-text-primary);
  }

  &__item &__check {
    flex-shrink: 0;
    width: calc(var(--icon-size-sm) + var(--space-2));
    height: calc(var(--icon-size-sm) + var(--space-2));
    margin-left: auto;
    color: var(--accent-text);
  }
}

.select-base--up .select-base-options {
  top: auto;
  bottom: 100%;
  border-radius: var(--radius-input) var(--radius-input) 0 0;
}
</style>
