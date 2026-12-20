import { useCoreStore, useNotificationStore } from '@/05-entities'
import { isWindowMinimized, listenLaunchSteps, listenGameExit, listenGameStarted, getNotificationIcon } from '@/06-shared/api'
import {
  createSingletonListeners,
  reportError,
  DOWNLOAD_STEP_IDS,
  FLOW_ENTRY_STEP_IDS,
  OPTIONAL_SYNC_STEP_IDS,
  STEP_IDS,
  isNotificationPermissionGranted,
  requestNotificationPermission,
  sendOsNotification,
  type NotificationOptions,
  type GameExitInfo,
  type StepEvent,
} from '@/06-shared'

const GAME_START_TITLE = 'Игра запущена'
const gameStartBody = (username: string): string => `Сессия ${username} запущена, лаунчер ждёт в трее`
const GAME_EXIT_OK_TITLE = 'Игра завершена'
const gameExitOkBody = (username: string): string => `Игра ${username} закрыта, лаунчер ждёт в трее`
const PENDING_START_TTL_MS = 60_000

type GameExitChannel = 'os' | 'toast'

const gameExitReason = (info: GameExitInfo, channel: GameExitChannel): string => {
  if (info.reason) return `Игра ${info.username}: ${info.reason}`
  if (info.code != null) {
    return channel === 'os'
      ? `Процесс игры ${info.username} завершился с кодом ${info.code}`
      : `Игра ${info.username} завершилась с ошибкой (код ${info.code})`
  }
  return channel === 'os'
    ? `Процесс игры ${info.username} был аварийно завершён`
    : `Игра ${info.username} была аварийно завершена`
}

const systemNotificationsListeners = createSingletonListeners()
let downloadRan = false
let notificationIcon: string | null | undefined
let pendingStartUsername: string | null = null
let pendingStartAt = 0

const resolveNotificationIcon = async (): Promise<string | null> => {
  if (notificationIcon === undefined) {
    try {
      notificationIcon = await getNotificationIcon()
      return notificationIcon
    } catch (e: unknown) {
      reportError('Не удалось получить иконку для уведомлений', e)
      return null
    }
  }
  return notificationIcon
}

export function useSystemNotifications(): {
  sendSystemNotification: (title: string, body: string) => Promise<void>
  startSystemNotifications: () => Promise<void>
} {
  const coreStore = useCoreStore()
  const notification = useNotificationStore()

  const isWindowHidden = async (): Promise<boolean> => {
    if (document.visibilityState === 'hidden') return true
    return isWindowMinimized()
  }

  const sendSystemNotification = async (title: string, body: string): Promise<void> => {
    if (!(coreStore.launcherConfig?.systemNotifications ?? true)) return
    try {
      if (!(await isWindowHidden())) return
      let granted = await isNotificationPermissionGranted()
      if (!granted) {
        granted = (await requestNotificationPermission()) === 'granted'
      }
      if (granted) {
        const payload: NotificationOptions = { title, body }
        const icon = await resolveNotificationIcon()
        if (icon) payload.icon = icon
        await sendOsNotification(payload)
      }
    } catch (e: unknown) {
      reportError('Не удалось отправить системное уведомление', e)
    }
  }

  const handleStepEvent = (event: StepEvent): void => {
    if (event.type === 'started') {
      if (FLOW_ENTRY_STEP_IDS.has(event.id) || event.id === STEP_IDS.javaExtract) {
        downloadRan = false
      }
      if (event.id === STEP_IDS.launchConfig && downloadRan) {
        downloadRan = false
        void sendSystemNotification('Файлы загружены', 'Все файлы проекта загружены, запускаем игру')
      }
    }
    if (event.type === 'finished' && !event.skipped) {
      if (event.id === STEP_IDS.javaExtract) {
        void sendSystemNotification('Java установлена', 'Загрузка и распаковка Java завершены')
      }
      if (DOWNLOAD_STEP_IDS.has(event.id)) {
        downloadRan = true
      }
    }
    if (event.type === 'failed') {
      if (OPTIONAL_SYNC_STEP_IDS.has(event.id)) return
      void sendSystemNotification('Не удалось запустить игру', event.message)
    }
  }

  const sendStartNotification = async (): Promise<void> => {
    const username = pendingStartUsername
    if (username === null) return
    pendingStartUsername = null
    if (Date.now() - pendingStartAt > PENDING_START_TTL_MS) return
    await sendSystemNotification(GAME_START_TITLE, gameStartBody(username))
  }

  const handleGameStarted = async (username: string): Promise<void> => {
    pendingStartUsername = username
    pendingStartAt = Date.now()
    if (!(await isWindowHidden())) return
    await sendStartNotification()
  }

  const handleVisibilityChange = (): void => {
    if (document.visibilityState !== 'hidden') return
    void sendStartNotification()
  }

  const handleGameExit = async (info: GameExitInfo): Promise<void> => {
    pendingStartUsername = null
    if (info.killedByLauncher) return
    const windowHidden = await isWindowHidden()
    if (info.success) {
      if (windowHidden) {
        await sendSystemNotification(GAME_EXIT_OK_TITLE, gameExitOkBody(info.username))
      }
      return
    }
    if (windowHidden) {
      await sendSystemNotification('Игра завершилась с ошибкой', gameExitReason(info, 'os'))
      return
    }
    notification.show(gameExitReason(info, 'toast'))
  }

  const startSystemNotifications = async (): Promise<void> => {
    if (systemNotificationsListeners.isStarted()) return
    try {
      await systemNotificationsListeners.start(async (track): Promise<void> => {
        document.addEventListener('visibilitychange', handleVisibilityChange)
        track((): void => {
          document.removeEventListener('visibilitychange', handleVisibilityChange)
        })
        track(await listenLaunchSteps(handleStepEvent))
        track(await listenGameStarted(handleGameStarted))
        track(await listenGameExit(handleGameExit))
      })
    } catch (e: unknown) {
      reportError('Не удалось запустить поток системных уведомлений', e)
    }
  }

  return {
    sendSystemNotification,
    startSystemNotifications,
  }
}
