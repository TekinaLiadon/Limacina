<script setup lang="ts" generic="T extends string | number | null">
import { computed, ref, useAttrs, watch } from 'vue'
import { randomId } from '@/06-shared/utils/utils'
import { useDropdownPanel } from '@/06-shared/utils/useDropdownPanel'
import { useListboxNavigation } from '@/06-shared/utils/useListboxNavigation'
import { applyNumberStep } from '@/06-shared/utils/numberStep'
import OpenEye from '@/06-shared/components/svg/OpenEye.vue'
import ClosedEye from '@/06-shared/components/svg/ClosedEye.vue'

const SUGGEST_MAX_VISIBLE = 7

const props = withDefaults(defineProps<{
  modelValue: T
  label?: string
  placeholder?: string
  type?: 'text' | 'password' | 'number'
  list?: string[]
  readonly?: boolean
  disabled?: boolean
  size?: 'default' | 'compact'
  align?: 'start' | 'center'
  invalid?: boolean
  hint?: string
  ariaLabel?: string
}>(), {
  type: 'text',
  list: (): string[] => [],
})

const emit = defineEmits<{
  'update:modelValue': [value: T]
  change: [value: T]
}>()

defineOptions({ inheritAttrs: false })

const attrs = useAttrs()
const inputAttrs = computed((): Record<string, unknown> => {
  const { class: _rootClass, ...rest } = attrs
  return rest
})

const consumerAttr = (name: string): string | undefined => {
  const value = attrs[name]
  return typeof value === 'string' ? value : undefined
}

const invalidAttr = (): 'true' | 'false' | 'grammar' | 'spelling' | undefined => {
  if (props.invalid) return 'true'
  const value = consumerAttr('aria-invalid')
  return value === 'true' || value === 'false' || value === 'grammar' || value === 'spelling' ? value : undefined
}

const id = randomId()
const listboxId = randomId()
const hintId = randomId()

const showPassword = ref(false)
const wrapperRef = ref<HTMLDivElement | null>(null)
const {
  shown: showDropdown,
  open: openDropdown,
  openUp,
  maxHeight,
  panelRef,
  close: closeDropdown,
} = useDropdownPanel(
  wrapperRef,
  (): boolean => props.disabled,
  (): number => SUGGEST_MAX_VISIBLE,
)

const hasSuggests = computed((): boolean => props.list.length > 0)

const ariaLabelAttr = computed((): string | undefined => {
  if (props.label) return undefined
  return props.ariaLabel || undefined
})

const listboxName = computed((): string => props.label || props.placeholder || 'Варианты')

const isDropdownExpanded = computed((): boolean => hasSuggests.value && showDropdown.value && filteredList.value.length > 0)

const inputType = computed((): string => {
  if (props.type !== 'password') return props.type
  return showPassword.value ? 'text' : 'password'
})

const filteredList = computed((): string[] => {
  if (props.list.length === 0) return []

  const typed = typeof props.modelValue === 'string' ? props.modelValue.toLowerCase() : ''
  return props.list.filter((item) => item.toLowerCase().includes(typed))
})

const emitValue = (value: string | number): void => {
  emit('update:modelValue', (props.type === 'number' && value === '' ? null : value) as T)
}

const readAttrNumber = (value: unknown): number | undefined => {
  if (value === undefined || value === null || value === '') return undefined

  const parsed = typeof value === 'number' ? value : Number(value)
  return Number.isFinite(parsed) ? parsed : undefined
}

const readTypedNumber = (): number => {
  const raw = wrapperRef.value?.querySelector('input')?.value.trim() ?? ''
  return raw === '' ? Number.NaN : Number(raw)
}

const stepBase = (min: number | undefined, step: number): number => {
  if (typeof props.modelValue === 'number' && Number.isFinite(props.modelValue)) return props.modelValue
  if (min === undefined) return 0
  return min - step
}

const stepNumber = (delta: 1 | -1): void => {
  const step = readAttrNumber(attrs.step) ?? 1
  const min = readAttrNumber(attrs.min)
  const max = readAttrNumber(attrs.max)
  const typed = readTypedNumber()
  const base = Number.isFinite(typed) ? typed : stepBase(min, step)
  const next = applyNumberStep({ current: base, delta, step, min, max })

  emitValue(next)
  emit('change', next as T)
}

const emitChange = (event: Event): void => {
  const raw = (event.target as HTMLInputElement).value

  if (props.type === 'number') {
    const parsed = Number(raw)
    emit('change', (raw === '' || !Number.isFinite(parsed) ? null : parsed) as T)
    return
  }

  emit('change', raw as T)
}

const openList = (): void => {
  if (props.list.length === 0) return
  void openDropdown()
}

const data = computed({
  get: (): T => props.modelValue,
  set: (value: string | number): void => {
    emitValue(value)
    openList()
  },
})

const selectItem = (item: string): void => {
  emitValue(item)
  closeDropdown()
}

const { activeIndex, resetActive, navigationActions } = useListboxNavigation(
  (): number => filteredList.value.length,
  panelRef,
  (index: number): void => {
    const item = filteredList.value[index]
    if (item !== undefined) selectItem(item)
  },
)

watch(showDropdown, (shown: boolean): void => {
  if (shown) resetActive(0)
})

watch(filteredList, (): void => {
  resetActive(0)
})

const handleInputKeydown = (event: KeyboardEvent): void => {
  if (!showDropdown.value || filteredList.value.length === 0) return
  const action = navigationActions[event.key]
  if (!action) return
  event.preventDefault()
  action()
}
</script>

<template>
  <div class="input__core" :class="attrs.class">
    <div class="input__field" :class="{ 'input__field--labeled': props.label }">
      <label v-if="props.label" class="input__label" :for="id">
        {{ props.label }}
      </label>
      <div ref="wrapperRef" class="input__wrapper">
        <input
          v-bind="inputAttrs"
          :id="id"
          v-model="data"
          class="input__text"
          :class="{
            'input__text--password': props.type === 'password',
            'input__text--number': props.type === 'number',
            'input__text--compact': props.size === 'compact',
            'input__text--center': props.align === 'center',
            'input__text--action': $slots.action,
            'input__text--invalid': props.invalid,
            'input__text--disabled': props.disabled,
          }"
          :type="inputType"
          :placeholder="props.placeholder"
          :readonly="props.readonly"
          :disabled="props.disabled"
          :aria-label="ariaLabelAttr ?? consumerAttr('aria-label')"
          :aria-invalid="invalidAttr()"
          :aria-describedby="props.hint ? hintId : consumerAttr('aria-describedby')"
          :role="hasSuggests ? 'combobox' : undefined"
          :aria-expanded="hasSuggests ? isDropdownExpanded : undefined"
          :aria-haspopup="hasSuggests ? 'listbox' : undefined"
          :aria-controls="isDropdownExpanded ? listboxId : undefined"
          :aria-activedescendant="isDropdownExpanded ? `${listboxId}-opt-${activeIndex}` : undefined"
          @focus="openList"
          @change="emitChange"
          @keydown="handleInputKeydown"
          @focusout="closeDropdown"
        />
        <span v-if="$slots.action" class="input__action">
          <slot name="action" />
        </span>
        <span v-if="props.type === 'number'" class="input__stepper">
          <button
            type="button"
            class="input__step input__step--up"
            aria-label="Увеличить значение"
            tabindex="-1"
            :disabled="props.disabled || props.readonly"
            @mousedown.prevent
            @click="stepNumber(1)"
          />
          <button
            type="button"
            class="input__step input__step--down"
            aria-label="Уменьшить значение"
            tabindex="-1"
            :disabled="props.disabled || props.readonly"
            @mousedown.prevent
            @click="stepNumber(-1)"
          />
        </span>
        <div
          v-if="showDropdown && filteredList.length"
          :id="listboxId"
          ref="panelRef"
          class="input__dropdown"
          :class="{ 'input__dropdown--up': openUp }"
          role="listbox"
          :aria-label="listboxName"
          :style="{ maxHeight }"
        >
          <div
            v-for="(item, index) in filteredList"
            :key="`${item}-${index}`"
            :id="`${listboxId}-opt-${index}`"
            class="input__dropdown-item"
            :class="{ 'input__dropdown-item--active': index === activeIndex }"
            role="option"
            :aria-selected="item === data"
            @mousedown.prevent="selectItem(item)"
            @mousemove="activeIndex = index"
          >
            {{ item }}
          </div>
        </div>
        <button
          v-if="props.type === 'password'"
          type="button"
          class="input__eye"
          :aria-label="showPassword ? 'Скрыть пароль' : 'Показать пароль'"
          :aria-pressed="showPassword"
          @click="showPassword = !showPassword"
        >
          <OpenEye v-if="!showPassword" />
          <ClosedEye v-else />
        </button>
      </div>
    </div>
    <p v-if="props.hint" :id="hintId" class="input__hint" :class="{ 'input__hint--error': props.invalid }">
      {{ props.hint }}
    </p>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/breakpoints';
@use '@/01-app/assets/mixins';

.input {
  &__core {
    container-type: inline-size;
  }

  &__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);

    .input__label {
      display: block;
      font-size: var(--text-button);
      line-height: var(--leading-button);
      font-weight: var(--weight-medium);
      color: var(--login-text-secondary);
      text-align: left;
    }
  }

  &__hint {
    margin-top: calc(var(--space-8) - var(--space-2));
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-muted);

    &--error {
      color: var(--error);
    }
  }

  &__action {
    position: absolute;
    right: var(--space-12);
    display: flex;
    align-items: center;
    font-size: var(--text-caption);
    line-height: var(--leading-mono);
    color: var(--login-text-muted);
  }

  @container (min-width: #{breakpoints.$input-row-container}) {
    &__field--labeled {
      flex-direction: row;
      align-items: center;

      .input__label {
        margin-bottom: 0;
        flex: 0 0 auto;
        max-width: 40%;
      }

      .input__wrapper {
        flex: 1;
        min-width: 0;
      }
    }
  }

  &__text {
    padding: var(--space-8) var(--control-padding-x);
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-primary);
    border-radius: var(--radius-input);
    border: 1px solid var(--border-subtle);
    background-color: var(--surface-input);
    font-family: inherit;
    transition: box-shadow var(--duration-base) var(--ease-out), border-color var(--duration-base) var(--ease-out), background-color var(--duration-base) var(--ease-out);
    width: 100%;
    min-height: var(--control-height);
    box-sizing: border-box;

    &--password {
      padding-right: var(--control-icon-area);
    }

    &--number {
      padding-right: var(--number-stepper-width);
    }

    &--action {
      padding-right: var(--space-40);
    }

    &--compact {
      padding-top: 0;
      padding-bottom: 0;
      font-family: var(--font-mono);
      font-size: var(--text-caption);
      line-height: var(--leading-mono);
      font-variant-numeric: tabular-nums;
    }

    &--center {
      padding-left: calc(var(--number-stepper-width) + var(--space-8));
      text-align: center;
    }

    &--disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }

    &::placeholder {
      color: var(--login-text-muted);
    }

    &[type='number'] {
      appearance: textfield;

      &::-webkit-outer-spin-button,
      &::-webkit-inner-spin-button {
        appearance: none;
        margin: 0;
      }
    }

    &[type='password'] {
      &::-ms-reveal,
      &::-ms-clear {
        display: none;
      }
    }

    &:hover:not(&--disabled) {
      border-color: var(--border-strong);
    }

    &:focus {
      border-color: var(--border-strong);
      box-shadow: var(--ring-accent);
      outline: none;
    }

    &--invalid,
    &--invalid:focus {
      border-color: var(--error-border);
      box-shadow: inset 0 0 0 2px var(--error);
    }
  }

  &__wrapper {
    position: relative;
    display: flex;
    align-items: center;
  }

  &__dropdown {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    margin-top: var(--space-4);
    background: var(--login-bg-form);
    border-radius: var(--radius-input);
    padding: var(--space-4) 0;
    overflow-y: auto;
    z-index: var(--z-dropdown);
    box-shadow: var(--elevation-modal);
  }

  &__dropdown--up {
    @include mixins.options-panel-up;

    margin-top: 0;
    margin-bottom: var(--space-4);
  }

  &__dropdown-item {
    padding: var(--space-8) var(--control-padding-x);
    font-size: var(--text-body-sm);
    color: var(--login-text-secondary);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out);

    &:hover,
    &--active {
      background: var(--surface-hover);
      color: var(--login-text-primary);
    }
  }

  &__eye {
    position: absolute;
    right: calc(var(--control-padding-x) + 1px);
    background: none;
    border: none;
    cursor: pointer;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--login-text-muted);
    transition: color var(--duration-base) var(--ease-out);

    &:hover {
      color: var(--login-text-primary);
    }

    .icon {
      width: var(--icon-size);
      height: var(--icon-size);
    }
  }

  @include mixins.number-field-stepper-styles;

}
</style>
