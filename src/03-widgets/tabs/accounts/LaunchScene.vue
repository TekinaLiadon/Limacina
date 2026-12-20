<script setup lang="ts">
import { computed } from 'vue'
import AuthTabsWidget from './AuthTabsWidget.vue'
import LaunchProgressScene from './LaunchProgressScene.vue'
import ProjectBanner from './ProjectBanner.vue'
import HomeToolbar from './HomeToolbar.vue'
import LoadErrorRow from '@/03-widgets/common/LoadErrorRow.vue'
import type { AuthSubTab } from '@/05-entities'
import {
  Button,
  Icon,
  stripAnsi,
  type ReadinessRingNode,
  type ServerStatus,
  type StepProgressItem,
} from '@/06-shared'

type CharacterSource = InstanceType<typeof ProjectBanner>['$props']['characterSource']

const props = withDefaults(defineProps<{
  activeTab: AuthSubTab
  username: string
  hasSession: boolean
  isLoading: boolean
  isLaunching: boolean
  isCancelPending: boolean
  isInterrupted?: boolean
  progress: number
  steps: StepProgressItem[]
  sessionUsernames: string[]
  sessionViewDismissed?: boolean
  serverOffline?: boolean
  loginError?: string
  selectError?: string
  loginsError?: string
  showAuth: boolean
  showBack: boolean
  projectName: string
  versionLine: string
  serverStatus: ServerStatus | null
  width: number
  nodes: ReadinessRingNode[]
  isSingleProfile?: boolean
  characterSource?: CharacterSource
  isCharacterLoading?: boolean
  isRefreshing?: boolean
}>(), {
  isInterrupted: false,
  sessionViewDismissed: false,
  serverOffline: false,
  loginError: '',
  selectError: '',
  loginsError: '',
  isSingleProfile: false,
  characterSource: null,
  isCharacterLoading: false,
  isRefreshing: false,
})

const emit = defineEmits<{
  'update:activeTab': [tab: AuthSubTab]
  'launch': []
  'add-profile': []
  'readiness-action': [nodeId: string]
  'back-to-accounts': []
  'retry-logins': []
  'refresh': []
  'cancel': []
  'auth-back': []
  'copy-error': []
  'open-project': [rect: DOMRect]
  'open-account': [rect: DOMRect]
}>()

const bannerAccountName = computed((): string => props.hasSession ? props.username : '')

const visibleSessionUsernames = computed((): string[] => {
  if (props.isLaunching || props.sessionViewDismissed) return []
  return props.sessionUsernames
})

const modsNode = computed((): { state: ReadinessRingNode['state']; reason?: string } => {
  const node = props.nodes.find((item) => item.id === 'mods')
  if (node === undefined) return { state: 'checking' }
  return { state: node.state, reason: node.reason }
})

const sceneError = computed((): string => props.selectError || props.loginError)
const errorText = computed((): string => stripAnsi(sceneError.value))
const handleCopyError = (): void => {
  if (errorText.value === '') return
  emit('copy-error')
}
</script>

<template>
  <div class="launch-scene">
    <HomeToolbar
      v-if="!props.showAuth"
      :project-name="props.projectName"
      :server-status="props.serverStatus"
      :mods-node="modsNode"
      :account-name="props.username"
      :is-refreshing="props.isRefreshing"
      :server-offline="props.serverOffline"
      :is-single-profile="props.isSingleProfile"
      @refresh="emit('refresh')"
      @add-profile="emit('add-profile')"
      @readiness-action="emit('readiness-action', $event)"
      @open-project="emit('open-project', $event)"
      @open-account="emit('open-account', $event)"
    />

    <ProjectBanner
      :project-name="props.projectName"
      :version-line="props.versionLine"
      :server-offline="props.serverOffline"
      :account-name="bannerAccountName"
      :session-usernames="visibleSessionUsernames"
      :nodes="props.nodes"
      :width="props.width"
      :character-source="props.characterSource"
      :is-character-loading="props.isCharacterLoading"
      @launch="emit('launch')"
      @add-profile="emit('add-profile')"
      @back-to-accounts="emit('back-to-accounts')"
    >
      <template v-if="props.showAuth" #auth>
        <AuthTabsWidget
          :active-tab="props.activeTab"
          :show-back="props.showBack"
          @update:active-tab="emit('update:activeTab', $event)"
          @back="emit('auth-back')"
        />
      </template>
      <template v-else-if="props.isLaunching" #scene>
        <LaunchProgressScene
          :progress="props.progress"
          :steps="props.steps"
          :is-interrupted="props.isInterrupted"
          :is-cancel-pending="props.isCancelPending"
          :is-game-started="props.sessionUsernames.length > 0"
          @cancel="emit('cancel')"
        />
      </template>
    </ProjectBanner>

    <div v-if="!props.isLaunching && errorText" class="launch-scene__error">
      <div class="launch-scene__error-head">
        <Button
          class="btn-secondary btn-sm launch-scene__copy"
          @click="handleCopyError"
        >
          <Icon type="copy" class="btn__icon" />
          Копировать
        </Button>
      </div>
      <p class="launch-scene__error-text">{{ errorText }}</p>
    </div>

    <LoadErrorRow
      v-if="props.loginsError && !props.hasSession"
      class="launch-scene__logins-error"
      :message="`Не удалось загрузить список аккаунтов: ${props.loginsError}`"
      :is-loading="props.isLoading"
      @retry="emit('retry-logins')"
    />
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';

.launch-scene {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  gap: var(--space-16);
  width: 100%;
  min-width: 0;
  text-align: left;

  &__error {
    @include mixins.error-box;

    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  &__error-head {
    display: flex;
    justify-content: flex-end;
  }

  &__copy {
    flex-shrink: 0;
  }

  &__error-text {
    margin: 0;
    font: inherit;
    line-height: var(--leading-body-sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
}
</style>
