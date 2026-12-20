<script setup lang="ts">
import { computed } from 'vue'
import { Button, Icon, Tooltip, type ReadinessRingNode } from '@/06-shared'
import BannerCharacter from './BannerCharacter.vue'

type CharacterSource = InstanceType<typeof BannerCharacter>['$props']['source']

const props = withDefaults(defineProps<{
  projectName: string
  versionLine: string
  serverOffline: boolean
  accountName: string
  sessionUsernames: string[]
  nodes: ReadinessRingNode[]
  width: number
  characterSource?: CharacterSource
  isCharacterLoading?: boolean
}>(), {
  characterSource: null,
  isCharacterLoading: false,
})

const emit = defineEmits<{
  launch: []
  'add-profile': []
  'back-to-accounts': []
}>()

const isSession = computed((): boolean => props.sessionUsernames.length > 0)
const showCharacter = computed((): boolean => props.width >= 620)
const showAddProfile = computed((): boolean => props.width >= 760)
const isPlayDisabled = computed((): boolean => props.serverOffline || props.accountName.trim() === '')

const isReadinessChecking = computed((): boolean =>
  props.nodes.some((node) => node.state === 'checking'),
)

const hasReadinessIssue = computed((): boolean =>
  props.nodes.some((node) => node.state === 'not_ready' || node.state === 'error'),
)

const hint = computed((): string => {
  if (props.serverOffline) return 'Запуск заблокирован, ждём восстановления соединения'
  if (isReadinessChecking.value) return 'Проверка готовности...'
  if (hasReadinessIssue.value) return ''
  return 'Проверка пройдена, можно играть'
})

const sessionText = computed((): string => {
  const names = props.sessionUsernames.join(', ')
  const verb = props.sessionUsernames.length > 1 ? 'играют' : 'играет'
  return `${names} ${verb} на ${props.projectName}`
})

const handlePlay = (): void => {
  if (isPlayDisabled.value) return
  emit('launch')
}
</script>

<template>
  <div class="project-banner">
    <div v-if="props.serverOffline" class="project-banner__alert" role="alert">
      Сервер лаунчера недоступен, запуск и синхронизация файлов приостановлены. Мы продолжаем
      проверять соединение.
    </div>
    <section
      class="project-banner__card"
      :class="{
        'project-banner__card--auth': $slots.auth,
        'project-banner__card--scene': $slots.scene,
        'project-banner__card--no-character': !showCharacter,
      }"
    >
      <template v-if="$slots.scene">
        <slot name="scene" />
      </template>
      <template v-else>
        <div class="project-banner__content">
          <slot v-if="$slots.auth" name="auth" />
          <template v-else>
            <h1 class="project-banner__title">{{ props.projectName }}</h1>
            <p class="project-banner__version">{{ props.versionLine }}</p>
            <div v-if="isSession" class="project-banner__session">
              <span class="project-banner__session-dot" aria-hidden="true" />
              <div class="project-banner__session-body">
                <strong class="project-banner__session-title">Игра запущена</strong>
                <span class="project-banner__session-text">{{ sessionText }}</span>
              </div>
            </div>
            <p v-else-if="hint" class="project-banner__hint">{{ hint }}</p>
          </template>
        </div>
        <div v-if="!$slots.auth" class="project-banner__anchor">
          <div class="project-banner__actions">
            <Button
              v-if="isSession"
              class="btn-secondary project-banner__back"
              @click="emit('back-to-accounts')"
            >
              <svg class="project-banner__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <line x1="19" y1="12" x2="5" y2="12" />
                <polyline points="12 19 5 12 12 5" />
              </svg>
              Назад к аккаунтам
            </Button>
            <template v-else>
              <Tooltip content="Запустить игру">
                <Button
                  class="btn-primary project-banner__play"
                  :is-disabled="isPlayDisabled"
                  @click="handlePlay"
                >
                  <Icon type="play" class="project-banner__icon" />
                  Играть
                </Button>
              </Tooltip>
              <Button
                v-if="showAddProfile"
                class="btn-secondary project-banner__add-profile"
                @click="emit('add-profile')"
              >
                <Icon type="plus" class="project-banner__icon" />
                Добавить профиль
              </Button>
            </template>
          </div>
        </div>
        <div v-if="showCharacter" class="project-banner__scene">
          <BannerCharacter
            :source="props.characterSource"
            :is-loading="props.isCharacterLoading"
          />
        </div>
      </template>
    </section>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.project-banner {
  display: flex;
  flex-direction: column;
  text-align: left;

  &__alert {
    @include mixins.notice(error);

    min-height: 0;
    margin-bottom: var(--space-16);
    padding-block: var(--space-12);
  }

  &__card {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--home-character-column-width);
    grid-template-rows: 100%;
    height: var(--home-banner-height);
    padding: calc(var(--space-32) + var(--space-4));
    border-radius: var(--radius-card-lg);
    background: var(--surface-card);
    box-shadow: var(--elevation-raised), inset 0 0 0 1px var(--border-subtle);

    &--auth {
      height: var(--home-banner-height-auth);
    }

    &--no-character,
    &--scene {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  &__content {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  &__title {
    margin: 0;
    overflow-wrap: anywhere;
    font-family: var(--font-display);
    font-size: var(--text-display);
    font-weight: var(--weight-bold);
    line-height: var(--leading-display);
    letter-spacing: var(--tracking-display);
    color: var(--login-text-primary);
  }

  &__version {
    margin: calc(var(--space-12) + var(--space-2)) 0 0;
    overflow-wrap: anywhere;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-secondary);
  }

  &__hint {
    margin: var(--space-16) 0 0;
    overflow-wrap: anywhere;
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    color: var(--login-text-muted);
  }

  &__anchor {
    position: absolute;
    top: var(--home-banner-play-top);
    left: calc(var(--space-32) + var(--space-4));
    z-index: 2;
  }

  &__actions {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }

  &__icon {
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
    flex-shrink: 0;
  }

  &__actions .icon {
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
  }

  &__session {
    display: flex;
    align-items: flex-start;
    gap: var(--space-8);
    width: min(var(--home-session-panel-width), 100%);
    height: var(--home-session-panel-height);
    margin-top: calc(var(--space-8) + var(--space-2));
    padding: calc(var(--space-8) + var(--space-2)) var(--space-16);
    border-radius: var(--radius-card);
    background: var(--accent-subtle);
    box-shadow: inset 0 0 0 1px var(--accent-icon-fill);
  }

  &__session-dot {
    width: var(--indicator-dot-size);
    height: var(--indicator-dot-size);
    flex-shrink: 0;
    margin-top: calc(var(--space-4) + var(--space-2));
    border-radius: var(--radius-circle);
    background: var(--login-accent);
  }

  &__session-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  &__session-title {
    font-size: var(--text-body-sm);
    line-height: var(--leading-body-sm);
    font-weight: var(--weight-semibold);
    color: var(--login-text-primary);
  }

  &__session-text {
    overflow-wrap: anywhere;
    font-size: var(--text-caption);
    line-height: var(--leading-caption);
    color: var(--login-text-secondary);
  }

  &__scene {
    z-index: 1;
    grid-row: 1;
    grid-column: 2;
    place-self: center;
    width: var(--home-character-size);
    height: var(--home-character-size);
    pointer-events: none;
  }
}
</style>
