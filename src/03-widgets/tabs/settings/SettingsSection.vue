<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useId, useSlots, type VNode } from 'vue'
import { cssDurationMs } from '@/06-shared'

const props = withDefaults(defineProps<{
  title: string
  storageKey?: string
  variant?: 'danger'
}>(), {
  storageKey: '',
})

const slots = useSlots()
const bodyId = useId()
const isOpen = ref<boolean>(true)
const isAnimating = ref<boolean>(false)
const bodyRef = ref<HTMLElement | null>(null)
let clipTimer: ReturnType<typeof setTimeout> | undefined

const isDanger = computed((): boolean => props.variant === 'danger')
const isCollapsible = computed((): boolean => props.storageKey !== '')
const shouldClip = computed((): boolean => !isOpen.value || isAnimating.value)
const dangerLabel = computed((): string | undefined =>
  isDanger.value ? 'Опасная зона: действия необратимы' : undefined,
)
const rows = computed((): VNode[] => slots.default?.() ?? [])

const SectionRow = (rowProps: { node: VNode }): VNode => rowProps.node

onMounted((): void => {
  if (isCollapsible.value && localStorage.getItem(`limacina-section-${props.storageKey}`) === '0') {
    isOpen.value = false
  }
})

const clearAnimating = (): void => {
  isAnimating.value = false
  clearTimeout(clipTimer)
}

const toggle = (): void => {
  isOpen.value = !isOpen.value
  if (isCollapsible.value) {
    localStorage.setItem(`limacina-section-${props.storageKey}`, isOpen.value ? '1' : '0')
  }
  isAnimating.value = true
  clearTimeout(clipTimer)
  clipTimer = setTimeout(
    clearAnimating,
    cssDurationMs('--duration-base', 250) + 100,
  )
}

const handleTransitionEnd = (e: TransitionEvent): void => {
  if (e.target !== bodyRef.value || e.propertyName !== 'grid-template-rows') return
  clearAnimating()
}

onBeforeUnmount((): void => {
  clearTimeout(clipTimer)
})
</script>

<template>
  <section
    class="settings-section"
    :class="{ 'settings-section--danger': isDanger }"
    :aria-label="dangerLabel"
  >
    <h3 class="settings-section__title">
      <button
        v-if="isCollapsible"
        type="button"
        class="settings-section__head"
        :aria-expanded="isOpen"
        :aria-controls="bodyId"
        @click="toggle"
      >
        {{ title }}
        <svg
          class="settings-section__chevron"
          :class="{ 'settings-section__chevron--open': isOpen }"
          width="16"
          height="16"
          viewBox="0 0 16 16"
          fill="none"
        >
          <path d="M4 6l4 4 4-4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
        </svg>
      </button>
      <template v-else>{{ title }}</template>
    </h3>

    <div
      :id="bodyId"
      ref="bodyRef"
      class="settings-section__body"
      :class="{ 'settings-section__body--closed': isCollapsible && !isOpen }"
      @transitionend="handleTransitionEnd"
    >
      <div class="settings-section__inner" :class="{ 'settings-section__inner--clip': shouldClip }">
        <div v-for="(row, index) in rows" :key="index" class="settings-section__row">
          <SectionRow :node="row" />
        </div>
      </div>
    </div>
  </section>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.settings-section {
  @include mixins.settings-card;

  display: flex;
  flex-direction: column;
  padding: calc(var(--space-12) + var(--space-2)) var(--card-padding) var(--space-8);

  &__title {
    margin: 0 0 calc(var(--space-16) + var(--space-2));
    font-family: var(--font-display);
    font-size: var(--text-heading-xs);
    line-height: var(--leading-heading-xs);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
    transition: color var(--duration-base) var(--ease-out);
  }

  &__head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
    width: 100%;
    padding: 0;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;

    &:hover {
      color: var(--login-text-secondary);
    }
  }

  &__chevron {
    flex-shrink: 0;
    color: var(--login-text-muted);
    transition: transform var(--duration-base) var(--ease-out);

    &--open {
      transform: rotate(180deg);
    }
  }

  &__body {
    @include mixins.collapsible;
  }

  &__inner {
    @include mixins.settings-rows;

    &--clip {
      overflow: hidden;
      min-height: 0;
    }
  }

  &__row {
    & + & {
      border-top: 1px solid var(--border-subtle);
    }
  }

  &--danger &__title {
    color: var(--error);
  }
}
</style>
