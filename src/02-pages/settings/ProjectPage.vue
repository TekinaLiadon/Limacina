<script setup lang="ts">
import { computed } from 'vue'
import { useProjectSettings } from '@/04-features'
import { LOADER_LABELS, useCoreStore } from '@/05-entities'
import { ProjectBuild, ProjectRun, ProjectMods, ProjectJava, ProjectConnect, ProjectMaintenance, ProjectDanger, SettingsPageShell } from '@/03-widgets'

const coreStore = useCoreStore()

const {
  config,
  project,
  isDirty,
  isLoading,
  loadError,
  maxMemoryLimit,
  availableCpuCores,
  jvmArgsError,
  isSaving,
  isClearingConfig,
  isRefreshingManifests,
  isDeleting,
  canDeleteProject,
  serverConnectUrl,
  isLoadingConnectUrl,
  selectJavaFolder,
  handleSave,
  handleClearMinecraftConfig,
  handleRefreshManifests,
  handleDeleteProject,
  handleGetConnectUrl,
  handleCopyConnectUrl,
  loadConfig,
  retryLoad,
} = useProjectSettings()

const pageSubtitle = computed((): string => {
  const projectName = project.value?.projectName || coreStore.currentProject
  return `${projectName}, ${project.value?.mcVersion ?? ''}, ${LOADER_LABELS[project.value?.modLoader ?? 'vanilla']}`
})

const handleJavaReplaced = (): Promise<void> => loadConfig(coreStore.currentProject, true)
</script>

<template>
  <SettingsPageShell
    title="Проект"
    :subtitle="pageSubtitle"
    :is-loading="isLoading"
    :load-error="loadError"
    :is-saving="isSaving"
    :is-dirty="isDirty"
    @retry="retryLoad"
    @save="handleSave"
  >
    <ProjectBuild
      v-model:loader-version="config.loaderVersion"
      v-model:auto-join-server="config.autoJoinServer"
      :mc-version="project?.mcVersion ?? ''"
      :mod-loader="project?.modLoader ?? 'vanilla'"
      :is-refreshing="isRefreshingManifests"
      :is-saving="isSaving"
      @refresh="handleRefreshManifests"
    />

    <ProjectRun
      v-model:memory-range="config.memoryRange"
      v-model:jvm-args="config.jvmArgs"
      v-model:cpu-cores="config.cpuCores"
      :java-version="config.javaVersion"
      :max-memory-limit="maxMemoryLimit"
      :jvm-args-error="jvmArgsError"
      :available-cpu-cores="availableCpuCores"
    />

    <ProjectMods v-model:optional-mods="config.optionalMods" />

    <ProjectJava
      :java-path="config.javaPath"
      :mc-version="project?.mcVersion ?? ''"
      @browse="selectJavaFolder"
      @java-replaced="handleJavaReplaced"
    />

    <ProjectConnect
      v-if="project?.online === true"
      :url="serverConnectUrl"
      :is-loading="isLoadingConnectUrl"
      @get="handleGetConnectUrl"
      @copy="handleCopyConnectUrl"
    />

    <ProjectMaintenance />

    <ProjectDanger
      :can-delete="canDeleteProject"
      :is-clearing="isClearingConfig"
      :is-deleting="isDeleting"
      :project-name="project?.projectName || coreStore.currentProject"
      @clear-config="handleClearMinecraftConfig"
      @delete-project="handleDeleteProject"
    />
  </SettingsPageShell>
</template>
