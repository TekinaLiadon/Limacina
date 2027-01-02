<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { useListboxNavigation } from '@/06-shared'

const props = withDefaults(defineProps<{
  label: string
  rowCount: number
  deletable?: boolean
}>(), {
  deletable: false,
})

const emit = defineEmits<{
  confirm: [index: number]
  remove: [index: number]
  navigate: []
}>()

const panelRef = ref<HTMLElement | null>(null)
const menuId = useId()

const { activeIndex, menuActions } = useListboxNavigation(
  (): number => props.rowCount,
  panelRef,
  (index: number): void => emit('confirm', index),
)

const activeDescendant = computed((): string | undefined =>
  props.rowCount > 0 ? `${menuId}-row-${activeIndex.value}` : undefined,
)

const setActiveIndex = (index: number): void => {
  activeIndex.value = index
}

const handleMenuKeydown = (event: KeyboardEvent): void => {
  if (props.deletable && (event.key === 'Delete' || event.key === 'Backspace')) {
    event.preventDefault()
    emit('remove', activeIndex.value)
    return
  }
  const action = menuActions[event.key]
  if (!action) return
  event.preventDefault()
  emit('navigate')
  action()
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
    class="shell-menu"
    role="menu"
    :aria-label="props.label"
    tabindex="0"
    :aria-activedescendant="activeDescendant"
    @keydown="handleMenuKeydown"
  >
    <slot
      :menu-id="menuId"
      :active-index="activeIndex"
      :set-active-index="setActiveIndex"
    />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.shell-menu {
  @include mixins.menu-panel;
  @include mixins.shell-menu;

  width: 216px;
}
</style>
