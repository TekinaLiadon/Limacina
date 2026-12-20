<script setup lang="ts">
import { computed } from 'vue'
import Button from './Button.vue'
import PopupShell from './PopupShell.vue'
import type { ConfirmTone } from '@/06-shared/types'
import { randomId } from '@/06-shared/utils/utils'

const props = withDefaults(defineProps<{
  message: string
  visible: boolean
  title?: string
  confirmLabel?: string | undefined
  cancelLabel?: string | undefined
  tone?: ConfirmTone | undefined
}>(), {
  confirmLabel: 'Да',
  cancelLabel: 'Нет',
  tone: 'default',
})

const emit = defineEmits<{
  confirm: []
  cancel: []
}>()

const titleId = randomId()
const messageId = randomId()

const labelledById = computed((): string => (props.title ? titleId : messageId))
const confirmClass = computed((): string => (props.tone === 'danger' ? 'btn-danger' : 'btn-primary'))
</script>

<template>
  <PopupShell
    :visible="props.visible"
    :aria-labelledby="labelledById"
    panel-class="confirm-popup"
    @close="emit('cancel')"
  >
    <h2 v-if="props.title" :id="titleId" class="confirm-popup__title">{{ props.title }}</h2>
    <p :id="messageId" class="confirm-popup__message">{{ props.message }}</p>
    <div class="confirm-popup__actions">
      <Button v-focus class="btn-quiet confirm-popup__btn" @click="emit('cancel')">
        {{ props.cancelLabel }}
      </Button>
      <Button
        class="confirm-popup__btn confirm-popup__btn--confirm"
        :class="confirmClass"
        @click="emit('confirm')"
      >
        {{ props.confirmLabel }}
      </Button>
    </div>
  </PopupShell>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.confirm-popup {
  @include mixins.popup-card(var(--confirm-popup-max-width));

  --confirm-popup-action-width: 96px;

  padding: var(--space-24);
  box-shadow: var(--elevation-modal), inset 0 0 0 1px var(--border-strong);

  &__title {
    margin: 0 0 var(--space-8) 0;
    font-size: var(--text-heading-xs);
    line-height: var(--leading-heading-xs);
    font-weight: var(--weight-medium);
    color: var(--login-text-primary);
    text-align: left;
  }

  &__message {
    margin: 0 0 var(--space-24) 0;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-regular);
    color: var(--login-text-secondary);
    text-align: left;
  }

  &__actions {
    display: flex;
    justify-content: space-between;
    gap: var(--space-8);
  }

  &__btn {
    flex: 0 0 auto;
    height: var(--control-height);
    min-height: var(--control-height);
  }

  &__btn--confirm {
    width: var(--confirm-popup-action-width);
  }
}
</style>
