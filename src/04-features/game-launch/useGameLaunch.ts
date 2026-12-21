import { computed } from 'vue'
import {
  useCoreStore,
  useGameOptionsStore,
  useLaunchStore,
  useNotificationStore,
  LOADER_LABELS,
} from '@/05-entities'
import { getErrorMessage, initializeProject, setInitialized, clearInstallJournal, loadInstallJournal, recordInstallStep, downloadJava, downloadServerFile, downloadServerAdditive, downloadMinecraft, downloadServerSync, startMinecraft, exitLauncher } from '@/06-shared/api'
import {
  reportError,
  STEP_IDS,
  stepPlanItems,
  type StepPlanItem,
  type ProjectConfig,
  type StepProgressItem,
} from '@/06-shared'
import { useLaunchStepsStream } from './useLaunchStepsStream'

type StepAction = () => Promise<void>

const LAUNCH_ACTION: StepAction = startMinecraft

const JAVA_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.javaCheck,
  STEP_IDS.javaDownload,
  STEP_IDS.javaExtract,
])

const SERVER_FILES_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.filesList,
  STEP_IDS.filesDownload,
])

const ADDITIVE_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.additiveList,
  STEP_IDS.additiveDownload,
])

const SYNC_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.syncList,
  STEP_IDS.syncDownload,
])

const OPTIONAL_MODS_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.modsOptionalList,
  STEP_IDS.modsOptionalDownload,
])

const SYNC_CLEAN_STEPS: StepPlanItem[] = stepPlanItems([STEP_IDS.syncClean])

function syncSteps(config: ProjectConfig): StepPlanItem[] {
  const steps: StepPlanItem[] = [...SYNC_STEPS]
  if (config.modLoader !== 'vanilla') steps.push(...OPTIONAL_MODS_STEPS)
  steps.push(...SYNC_CLEAN_STEPS)
  return steps
}

const MINECRAFT_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.mcManifest,
  STEP_IDS.mcVersion,
  STEP_IDS.mcJar,
  STEP_IDS.mcLibs,
  STEP_IDS.mcNatives,
  STEP_IDS.mcAssetsIndex,
  STEP_IDS.mcAssets,
])

const LAUNCH_STEPS: StepPlanItem[] = stepPlanItems([
  STEP_IDS.launchConfig,
  STEP_IDS.launchProcess,
  STEP_IDS.launchWindow,
])

function loaderSteps(config: ProjectConfig): StepPlanItem[] {
  if (config.modLoader === 'vanilla') return []
  return [{ key: STEP_IDS.loader, label: `Установка ${LOADER_LABELS[config.modLoader]}` }]
}

interface ActionStep {
  key: string | null
  plan: StepPlanItem[]
  action: StepAction
}

function buildInstallSteps(config: ProjectConfig, installMinecraft: StepAction): ActionStep[] {
  const steps: ActionStep[] = [{ key: 'install.java', plan: JAVA_STEPS, action: downloadJava }]
  if (config.online) {
    steps.push({ key: 'install.files', plan: SERVER_FILES_STEPS, action: downloadServerFile })
    steps.push({ key: 'install.additive', plan: ADDITIVE_STEPS, action: downloadServerAdditive })
    steps.push({ key: 'install.sync', plan: syncSteps(config), action: downloadServerSync })
  }
  steps.push({
    key: 'install.minecraft',
    plan: [...MINECRAFT_STEPS, ...loaderSteps(config)],
    action: installMinecraft,
  })
  steps.push({ key: null, plan: LAUNCH_STEPS, action: LAUNCH_ACTION })
  return steps
}

function buildLaunchPlan(config: ProjectConfig): StepPlanItem[] {
  const plan: StepPlanItem[] = []
  if (config.online) {
    plan.push(...ADDITIVE_STEPS)
    plan.push(...syncSteps(config))
  }
  plan.push(...LAUNCH_STEPS)
  return plan
}

function buildLaunchActions(config: ProjectConfig): ActionStep[] {
  const steps: ActionStep[] = []
  if (config.online) {
    steps.push({ key: null, plan: [], action: downloadServerAdditive })
    steps.push({ key: null, plan: [], action: downloadServerSync })
  }
  steps.push({ key: null, plan: [], action: LAUNCH_ACTION })
  return steps
}

function buildInstallFingerprint(config: ProjectConfig): string {
  return [
    'v3',
    config.mcVersion,
    config.modLoader,
    config.loaderVersion ?? '',
    config.online ? (config.serverUrl ?? '') : 'offline',
  ].join('|')
}

export function useGameLaunch() {
  const coreStore = useCoreStore()
  const launch = useLaunchStore()
  const notification = useNotificationStore()
  const gameOptions = useGameOptionsStore()
  const { resetLaunchSteps, prefillLaunchSteps, flushLaunchSteps } = useLaunchStepsStream()

  const launchSteps = computed((): StepProgressItem[] => launch.launchSteps)
  const activeProgress = computed((): number => launch.activeProgress)

  const installMinecraft = async (): Promise<void> => {
    const project = coreStore.currentProject
    await downloadMinecraft(gameOptions.pendingFor(project))
    gameOptions.clearPending(project)
  }

  const reportJournalFailure = (message: string, error: unknown): void => {
    notification.show(message)
    reportError(message, error)
  }

  const failStep = async (error: unknown, isCancelled?: () => boolean): Promise<void> => {
    if (isCancelled?.()) return
    await flushLaunchSteps()
    reportError('Не удалось запустить игру', error)
    launch.failActiveStep(getErrorMessage(error))
  }

  const initializeConfig = async (isCancelled?: () => boolean): Promise<ProjectConfig | null> => {
    try {
      return await initializeProject(coreStore.currentProject)
    } catch (e: unknown) {
      if (isCancelled?.()) return null
      resetLaunchSteps()
      reportError('Не удалось подготовить запуск игры', e)
      launch.failActive(getErrorMessage(e))
      return null
    }
  }

  const readJournalSkipKeys = async (
    actionSteps: ActionStep[],
    fingerprint: string,
  ): Promise<Set<string>> => {
    const skipKeys = new Set<string>()
    const journalKeys = actionSteps.flatMap((step) => (step.key !== null ? [step.key] : []))
    try {
      for (const key of await loadInstallJournal(coreStore.currentProject, fingerprint, journalKeys)) {
        skipKeys.add(key)
      }
    } catch (e: unknown) {
      reportJournalFailure('Не удалось прочитать журнал установки, возможно повторное скачивание файлов', e)
    }
    return skipKeys
  }

  const markSkippedPlanSteps = (actionSteps: ActionStep[], skipKeys: Set<string>): void => {
    const skippedPlanKeys = new Set<string>(
      actionSteps
        .filter((step) => step.key !== null && skipKeys.has(step.key))
        .flatMap((step) => step.plan.map((item) => item.key)),
    )
    launch.markStepsSkipped(skippedPlanKeys)
  }

  const runStep = async (
    step: ActionStep,
    fingerprint: string,
    isCancelled?: () => boolean,
  ): Promise<boolean> => {
    try {
      await step.action()
    } catch (error: unknown) {
      await failStep(error, isCancelled)
      return false
    }
    if (step.key !== null) {
      try {
        await recordInstallStep(coreStore.currentProject, fingerprint, step.key)
      } catch (e: unknown) {
        reportJournalFailure('Не удалось записать журнал установки, при прерывании шаг повторится', e)
      }
    }
    return true
  }

  const runActionSteps = async (
    actionSteps: ActionStep[],
    skipKeys: Set<string>,
    fingerprint: string,
    isCancelled?: () => boolean,
  ): Promise<boolean> => {
    for (const step of actionSteps) {
      if (isCancelled?.()) return false
      if (step.key !== null && skipKeys.has(step.key)) continue
      if (!(await runStep(step, fingerprint, isCancelled))) return false
    }
    return true
  }

  const finalizeInstall = async (): Promise<boolean> => {
    try {
      await clearInstallJournal(coreStore.currentProject)
    } catch (e: unknown) {
      reportJournalFailure('Не удалось очистить журнал установки, на запуск это не повлияет', e)
    }
    try {
      coreStore.setProjectConfig(await setInitialized())
    } catch (error: unknown) {
      await failStep(error)
      return false
    }
    return true
  }

  const closeIfRequested = async (): Promise<boolean> => {
    if (!coreStore.launcherConfig?.closeAfterLaunch) return false
    try {
      await exitLauncher()
    } catch (error: unknown) {
      await failStep(error)
    }
    return true
  }

  const executeSteps = async (isCancelled?: () => boolean): Promise<void> => {
    const config = await initializeConfig(isCancelled)
    if (config === null || isCancelled?.()) return
    coreStore.setProjectConfig(config)

    const isInstall = !config.initialized
    const actionSteps: ActionStep[] = isInstall
      ? buildInstallSteps(config, installMinecraft)
      : buildLaunchActions(config)
    const plan: StepPlanItem[] = isInstall
      ? actionSteps.flatMap((step) => step.plan)
      : buildLaunchPlan(config)

    prefillLaunchSteps(plan)
    launch.clearLoginError()

    const fingerprint = buildInstallFingerprint(config)
    const skipKeys = isInstall ? await readJournalSkipKeys(actionSteps, fingerprint) : new Set<string>()
    if (isInstall && skipKeys.size > 0) markSkippedPlanSteps(actionSteps, skipKeys)

    if (!(await runActionSteps(actionSteps, skipKeys, fingerprint, isCancelled))) return

    launch.commitLaunch()

    if (isInstall && !(await finalizeInstall())) return
    if (await closeIfRequested()) return

    await flushLaunchSteps()
    resetLaunchSteps()
    launch.finishLaunch()
  }

  return {
    launchSteps,
    activeProgress,
    executeSteps,
  }
}
