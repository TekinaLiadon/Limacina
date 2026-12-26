<script setup lang="ts">
import { computed, ref } from 'vue'
import { useEscape } from '@/06-shared/utils/useEscape'
import { useFocusTrap } from '@/06-shared/utils/useFocusTrap'
import { randomId } from '@/06-shared/utils/utils'

const props = defineProps<{
  visible: boolean
  persistent?: boolean
  title?: string
  ariaLabel?: string
  ariaLabelledby?: string
  panelClass?: string
  overlayClass?: string
}>()

const emit = defineEmits<{
  close: []
}>()

const panelRef = ref<HTMLDivElement | null>(null)

const isMounted = computed((): boolean => props.persistent || props.visible)
const isShown = computed((): boolean => !props.persistent || props.visible)

const titleId = randomId()
const labelledBy = computed((): string | undefined => props.ariaLabelledby ?? (props.title ? titleId : undefined))

const layerToken = Symbol()
useFocusTrap(panelRef, (): boolean => props.visible, layerToken)
useEscape((): boolean => props.visible, (): void => emit('close'), layerToken)
</script>

<template>
  <Teleport to="body">
    <Transition name="popup">
      <div
        v-if="isMounted"
        v-show="isShown"
        class="popup-shell__overlay"
        :class="props.overlayClass"
        @click.self="emit('close')"
      >
        <div
          ref="panelRef"
          class="popup-shell__panel popup-panel"
          :class="props.panelClass"
          role="dialog"
          aria-modal="true"
          tabindex="-1"
          :aria-label="props.ariaLabel"
          :aria-labelledby="labelledBy"
        >
          <h2 v-if="props.title" :id="titleId" class="popup-shell__title">{{ props.title }}</h2>
          <slot />
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.popup-shell__overlay {
  @include mixins.popup-overlay;
}

.popup-shell__title {
  @include mixins.popup-title;

  margin: 0;
}
</style>
