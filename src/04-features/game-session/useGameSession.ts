import { useLaunchStore } from '@/05-entities'
import { getGameState, listenGameExit, listenGameStarted } from '@/06-shared/api'
import { createSingletonListeners, reportError, type GameExitInfo } from '@/06-shared'

let syncGameSessionPromise: Promise<void> | null = null
let latestHydrationId = 0
let sessionEventCount = 0
const gameSessionListeners = createSingletonListeners()

const hydrateSessionState = async (): Promise<boolean> => {
  const launchStore = useLaunchStore()
  const hydrationId = ++latestHydrationId
  const eventsAtHydrationStart = sessionEventCount
  try {
    const usernames = await getGameState()
    if (hydrationId !== latestHydrationId || eventsAtHydrationStart !== sessionEventCount) return true
    launchStore.setGameSessions(usernames)
    return true
  } catch (e: unknown) {
    reportError('Не удалось получить состояние игровой сессии', e)
    return false
  }
}

const runSessionSync = async (): Promise<void> => {
  try {
    await gameSessionListeners.start(async (track): Promise<void> => {
      track(await listenGameStarted((username: string): void => {
        sessionEventCount += 1
        useLaunchStore().addGameSession(username)
      }))
      track(await listenGameExit((info: GameExitInfo): void => {
        sessionEventCount += 1
        useLaunchStore().removeGameSession(info.username)
      }))
    })
  } catch (e: unknown) {
    syncGameSessionPromise = null
    reportError('Не удалось запустить синхронизацию игровой сессии', e)
    return
  }

  await hydrateSessionState()
}

export const syncGameSession = (): Promise<void> => {
  if (syncGameSessionPromise === null) syncGameSessionPromise = runSessionSync()
  return syncGameSessionPromise
}

export const resyncGameSession = async (): Promise<boolean> => {
  await syncGameSession()
  return hydrateSessionState()
}

export function useGameSession(): {
  startGameSessionSync: () => Promise<void>
  resyncGameSession: () => Promise<boolean>
} {
  return {
    startGameSessionSync: syncGameSession,
    resyncGameSession,
  }
}
