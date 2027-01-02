<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { Button, NavRow, type FiguraAvatarEntry } from '@/06-shared'
import { useCoreStore } from '@/05-entities'
import { FIGURA_ARCHIVE_MAX_BYTES, useFiguraAvatarUpload, useFiguraAvatars } from '@/04-features'
import UserContentList from '../UserContentList.vue'
import {
  EMPTY_STATES,
  ERRORS,
  FIGURA_ARCHIVE_HINT,
  FIGURA_REFRESH_LABEL,
  FIGURA_UPLOAD_LABEL,
  FORMAT_HINTS,
  MODEL_TAB_TITLES,
} from './copy'
import FiguraViewer from './FiguraViewer.vue'

const props = withDefaults(defineProps<{
  active?: boolean
}>(), { active: true })

const coreStore = useCoreStore()

const {
  avatars,
  selectedName,
  selected,
  isListLoading,
  listError,
  modelError,
  textureError,
  viewerSource,
  loadList,
  selectAvatar,
} = useFiguraAvatars()

const refresh = async (): Promise<void> => {
  await loadList()
}

const handleArchiveInstalled = async (name: string): Promise<void> => {
  await refresh()
  await selectAvatar(name)
}

const { isInstalling, isDragOver, installError, openArchiveDialog } = useFiguraAvatarUpload({
  onInstalled: (name: string): void => {
    void handleArchiveInstalled(name)
  },
  dropEnabled: (): boolean => props.active,
})

const isViewerTextureFailed = ref<boolean>(false)

const isCatalogEmpty = computed((): boolean =>
  avatars.value !== null && avatars.value.length === 0,
)

const avatarList = computed((): FiguraAvatarEntry[] => avatars.value ?? [])

const textureMessage = computed((): string =>
  textureError.value !== '' || isViewerTextureFailed.value ? ERRORS.figuraTextureMissing : '',
)

const viewerHint = computed((): string => {
  if (selected.value !== null) return ''
  if (isCatalogEmpty.value) return EMPTY_STATES.figuraNoAvatars
  if (avatars.value === null) return ''
  return EMPTY_STATES.figuraNoSelection
})

const archiveHint = computed((): string => FORMAT_HINTS.figura(FIGURA_ARCHIVE_MAX_BYTES))

const select = async (name: string): Promise<void> => {
  await selectAvatar(name)
}

const avatarKey = (avatar: FiguraAvatarEntry): string => avatar.name

const isAvatarSelected = (avatar: FiguraAvatarEntry): boolean => selectedName.value === avatar.name

const handleTextureError = (): void => {
  isViewerTextureFailed.value = true
}

watch(viewerSource, (): void => {
  isViewerTextureFailed.value = false
})

watch((): string => coreStore.currentProject, (): void => {
  if (props.active) void loadList()
})

onMounted((): void => {
  if (props.active) void loadList()
})

watch((): boolean => props.active, (active: boolean, was: boolean): void => {
  if (active && !was) void loadList()
})
</script>

<template>
  <div class="model-tab__panel">
    <div class="model-tab__figura">
      <div v-if="isDragOver" class="model-tab__figura-drop">Отпустите архив</div>

      <div class="model-tab__viewer">
        <FiguraViewer v-if="props.active" :source="viewerSource" @texture-error="handleTextureError">
          <template v-if="viewerHint !== ''" #empty>{{ viewerHint }}</template>
        </FiguraViewer>
      </div>

      <div class="model-tab__figura-side">
        <div class="model-tab__figura-head">
          <Button
            class="btn-secondary model-tab__figura-upload"
            :is-loading="isInstalling"
            :is-disabled="isInstalling"
            @click="openArchiveDialog"
          >
            {{ FIGURA_UPLOAD_LABEL }}
          </Button>
          <Button
            class="btn-secondary model-tab__figura-refresh"
            :is-loading="isListLoading"
            :is-disabled="isListLoading"
            @click="refresh"
          >
            {{ FIGURA_REFRESH_LABEL }}
          </Button>
        </div>

        <p class="model-tab__figura-hint">{{ archiveHint }}</p>
        <p class="model-tab__figura-hint">{{ FIGURA_ARCHIVE_HINT }}</p>

        <UserContentList
          class="model-tab__figura-list"
          title=""
          :show-title="false"
          :items="avatarList"
          :item-key="avatarKey"
          :is-active="isAvatarSelected"
          :is-loading="isListLoading"
          :error="listError"
          :group-label="MODEL_TAB_TITLES.figura"
          empty-title=""
          empty-hint=""
          @retry="refresh"
        >
          <template #item="{ item: avatar, active }">
            <NavRow
              class="model-tab__figura-avatar"
              :class="{ 'model-tab__figura-avatar--active': active }"
              label=""
              :active="active"
              :aria-pressed="active"
              @select="select(avatar.name)"
            >
              <template #leading>
                <span class="model-tab__figura-avatar-info">
                  <span class="model-tab__figura-avatar-name">{{ avatar.name }}</span>
                  <span class="model-tab__figura-avatar-author">{{ avatar.authors.join(', ') }}</span>
                </span>
              </template>
              <template v-if="active" #trailing>
                <span class="model-tab__figura-badge">Выбран</span>
              </template>
            </NavRow>
          </template>
        </UserContentList>

        <p v-if="installError !== ''" class="model-tab__figura-error" role="alert">{{ installError }}</p>
        <p v-if="modelError !== ''" class="model-tab__figura-error" role="alert">{{ modelError }}</p>
        <p v-if="textureMessage !== ''" class="model-tab__figura-error" role="alert">{{ textureMessage }}</p>

        <div v-if="selected" class="model-tab__figura-card">
          <span class="model-tab__figura-card-name">{{ selected.name }}</span>
          <span class="model-tab__figura-card-author">{{ selected.authors.join(', ') }}</span>
          <p class="model-tab__figura-card-description">{{ selected.description }}</p>
        </div>
      </div>
    </div>
  </div>
</template>

<style lang="scss">
@use '@/01-app/assets/mixins';
@use '@/01-app/assets/breakpoints';

.model-tab__figura {
  position: relative;
  display: grid;
  grid-template-columns: calc(var(--space-48) * 5) minmax(0, 1fr);
  gap: var(--space-20);
  align-items: start;
}

.model-tab__figura-drop {
  @include mixins.drop-overlay;
}

.model-tab__figura-side {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);
  min-width: 0;
}

.model-tab__figura-error {
  @include mixins.error-box;
}

.model-tab__figura-head {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  flex-wrap: wrap;
}

.model-tab__figura-refresh,
.model-tab__figura-upload {
  flex-shrink: 0;
}

.model-tab__figura-hint {
  @include mixins.caption-hint(left);
}

.model-tab__figura-avatar.nav-row {
  @include mixins.subtle-card(var(--pad-control));

  gap: var(--space-8);
  height: auto;
  min-height: var(--control-height-lg);
  color: var(--login-text-primary);
  transition: background-color var(--duration-base) var(--ease-out), color var(--duration-base) var(--ease-out);

  &::before {
    display: none;
  }

  &:hover:not(.nav-row--active) {
    background: var(--surface-hover);
  }

  &.nav-row--active {
    background: var(--accent-active-bg);
  }

  .nav-row__label {
    display: none;
  }

  .nav-row__leading {
    flex: 1;
    min-width: 0;
    margin-left: 0;
  }

  .nav-row__trailing {
    margin-left: auto;
  }
}

.model-tab__figura-avatar-info {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-width: 0;
}

.model-tab__figura-avatar-name {
  @include mixins.text(button, primary);
  @include mixins.truncate;
}

.model-tab__figura-avatar-author {
  @include mixins.text(caption, muted);
  @include mixins.truncate;
}

.model-tab__figura-avatar--active .model-tab__figura-avatar-name,
.model-tab__figura-avatar--active .model-tab__figura-avatar-author {
  color: var(--accent-text);
}

.model-tab__figura-badge {
  @include mixins.badge(var(--accent-text));

  margin-left: auto;
  background: var(--accent-active-bg);
  font-weight: var(--weight-medium);
}

.model-tab__figura-card {
  @include mixins.subtle-card-column;

  align-items: flex-start;
}

.model-tab__figura-card-name {
  @include mixins.text(button, primary);
}

.model-tab__figura-card-author {
  @include mixins.text(caption, muted);
}

.model-tab__figura-card-description {
  @include mixins.text(body-sm, secondary);
}

@include breakpoints.media-under-md {
  .model-tab__figura {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
