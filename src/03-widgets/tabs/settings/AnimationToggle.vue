<script setup lang="ts">
import { Checkbox } from '@/06-shared'
import { useAnimationSettings } from '@/04-features'

defineProps<{
  ariaLabelledby?: string
}>()

const { animationsEnabled, toggleAnimations } = useAnimationSettings()
</script>

<template>
  <Checkbox
    :model-value="animationsEnabled"
    :aria-labelledby="ariaLabelledby"
    @update:model-value="toggleAnimations()"
  />
</template>
