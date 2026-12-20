<script setup lang="ts">
import SettingsRow from './SettingsRow.vue'

defineProps<{
  label: string
  value: string
}>()
</script>

<template>
  <SettingsRow class="settings-info-row" kind="info" :label="label" :value="value" />
</template>

<style lang="scss">
.settings-info-row {
  border-bottom: 1px solid var(--border-subtle);
}
</style>
