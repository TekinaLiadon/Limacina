<script setup lang="ts">
import { watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useSettingsDirtyGuard } from '@/04-features'
import { useCoreStore } from '@/05-entities'

const router = useRouter()
const route = useRoute()

const coreStore = useCoreStore()
useSettingsDirtyGuard()

watch((): boolean => coreStore.projectConfig !== null && coreStore.isOfflineProject, (offline) => {
  if (offline && route.name === 'SettingsAccount') router.replace({ name: 'SettingsLauncher' })
}, { immediate: true })
</script>

<template>
  <div class="settings-page">
    <router-view v-slot="{ Component }">
      <Transition name="page" mode="out-in">
        <component :is="Component" />
      </Transition>
    </router-view>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';
@use '@/01-app/assets/breakpoints';

.settings-page {
  @include mixins.page-scaffold(none);

  flex: 1;
  min-height: 0;
  height: 0;
  text-align: left;

  @include breakpoints.media-under-md {
    padding: var(--space-16);
  }
}
</style>
