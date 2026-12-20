<script setup lang="ts">
import Viewer3D from '../Viewer3D.vue'

const props = defineProps<{
  active: boolean
  hasModel: boolean
  emptyText: string
}>()
</script>

<template>
  <div v-if="props.active" class="model-tab__viewer" role="group" aria-label="Просмотр модели">
    <Viewer3D
      :min-zoom="8"
      :default-yaw="180"
      :empty="!props.hasModel"
      fullscreen-label="Просмотр модели"
    >
      <slot />
      <p v-if="!props.hasModel" class="model-tab__viewer-empty">{{ props.emptyText }}</p>
    </Viewer3D>
  </div>
</template>
