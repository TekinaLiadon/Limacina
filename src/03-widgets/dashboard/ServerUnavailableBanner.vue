<script setup lang="ts">
import { useServerStore } from '@/05-entities'

const serverStore = useServerStore()
</script>

<template>
  <div v-if="serverStore.isCurrentServerOffline" class="server-unavailable-banner" role="alert">
    <span class="server-unavailable-banner__text">
      Сервер лаунчера недоступен, запуск и синхронизация файлов приостановлены. Мы продолжаем
      проверять соединение.
    </span>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.server-unavailable-banner {
  @include mixins.notice(error);

  margin-bottom: var(--space-12);
}
</style>
