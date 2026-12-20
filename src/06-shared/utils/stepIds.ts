export const STEP_IDS = {
  javaCheck: 'java.check',
  javaDownload: 'java.download',
  javaExtract: 'java.extract',
  javaAltDownload: 'java.alt.download',
  javaAltExtract: 'java.alt.extract',
  filesList: 'files.list',
  filesDownload: 'files.download',
  additiveList: 'additive.list',
  additiveDownload: 'additive.download',
  syncList: 'sync.list',
  syncDownload: 'sync.download',
  syncClean: 'sync.clean',
  modsOptionalList: 'mods.optional.list',
  modsOptionalDownload: 'mods.optional.download',
  modsCheck: 'mods.check',
  mcManifest: 'mc.manifest',
  mcVersion: 'mc.version',
  mcJar: 'mc.jar',
  mcLibs: 'mc.libs',
  mcNatives: 'mc.natives',
  mcAssetsIndex: 'mc.assets.index',
  mcAssets: 'mc.assets',
  loader: 'loader',
  launchConfig: 'launch.config',
  launchProcess: 'launch.process',
  launchWindow: 'launch.window',
} as const

export type StepId = (typeof STEP_IDS)[keyof typeof STEP_IDS]

export const STEP_CATALOG: Record<StepId, string> = {
  [STEP_IDS.javaCheck]: 'Проверка Java',
  [STEP_IDS.javaDownload]: 'Скачивание Java',
  [STEP_IDS.javaExtract]: 'Распаковка Java',
  [STEP_IDS.javaAltDownload]: 'Скачивание Java',
  [STEP_IDS.javaAltExtract]: 'Распаковка Java',
  [STEP_IDS.filesList]: 'Получение списка обязательных файлов',
  [STEP_IDS.filesDownload]: 'Синхронизация обязательных файлов',
  [STEP_IDS.additiveList]: 'Получение списка добавочных папок',
  [STEP_IDS.additiveDownload]: 'Синхронизация добавочных папок',
  [STEP_IDS.syncList]: 'Получение списка обязательных папок',
  [STEP_IDS.syncDownload]: 'Синхронизация обязательных папок',
  [STEP_IDS.syncClean]: 'Очистка лишних файлов',
  [STEP_IDS.modsOptionalList]: 'Получение списка необязательных модов',
  [STEP_IDS.modsOptionalDownload]: 'Синхронизация необязательных модов',
  [STEP_IDS.modsCheck]: 'Моды',
  [STEP_IDS.mcManifest]: 'Загрузка манифеста версий',
  [STEP_IDS.mcVersion]: 'Загрузка манифеста версии',
  [STEP_IDS.mcJar]: 'Клиент игры',
  [STEP_IDS.mcLibs]: 'Библиотеки игры',
  [STEP_IDS.mcNatives]: 'Нативные библиотеки',
  [STEP_IDS.mcAssetsIndex]: 'Загрузка индекса ресурсов',
  [STEP_IDS.mcAssets]: 'Загрузка ресурсов',
  [STEP_IDS.loader]: 'Установка мод-лоадера',
  [STEP_IDS.launchConfig]: 'Подготовка конфигурации',
  [STEP_IDS.launchProcess]: 'Запуск процесса игры',
  [STEP_IDS.launchWindow]: 'Ожидание окна игры',
}

export interface StepPlanItem {
  key: StepId
  label: string
}

export function stepPlanItems(keys: readonly StepId[]): StepPlanItem[] {
  return keys.map((key) => ({ key, label: STEP_CATALOG[key] }))
}

const downloadStepIds: readonly StepId[] = [
  STEP_IDS.javaDownload,
  STEP_IDS.filesDownload,
  STEP_IDS.additiveDownload,
  STEP_IDS.syncDownload,
  STEP_IDS.mcJar,
  STEP_IDS.mcLibs,
  STEP_IDS.mcAssets,
  STEP_IDS.mcNatives,
  STEP_IDS.loader,
  STEP_IDS.modsOptionalDownload,
]

const flowEntryStepIds: readonly StepId[] = [STEP_IDS.javaCheck, STEP_IDS.filesList]

export const DOWNLOAD_STEP_IDS: ReadonlySet<string> = new Set(downloadStepIds)

export const FLOW_ENTRY_STEP_IDS: ReadonlySet<string> = new Set(flowEntryStepIds)

export const OPTIONAL_SYNC_STEP_IDS: ReadonlySet<string> = new Set([
  STEP_IDS.modsOptionalList,
  STEP_IDS.modsOptionalDownload,
])
