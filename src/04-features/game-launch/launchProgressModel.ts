import type { StepProgressItem } from '@/06-shared'

const WINDOW_LIMIT = 7
const PREPARING_TITLE = 'Подготовка запуска'
const LAUNCHING_TITLE = 'Запуск игры'

export interface LaunchDialState {
  fraction: number
  percent: number
  total: number
  done: number
  countLabel: string
  title: string
  isLaunchingGame: boolean
  currentId: string
  currentLabel: string
  currentProgress: string
  logLine: string
  steps: StepProgressItem[]
}

const clamp = (value: number, min: number, max: number): number =>
  Math.min(max, Math.max(min, value))

const trackedSteps = (steps: StepProgressItem[]): StepProgressItem[] =>
  steps.filter((step) => !step.untracked)

const findAnchorIndex = (steps: StepProgressItem[]): number => {
  const active = steps.findIndex((step) => step.status === 'active')
  if (active !== -1) return active
  const error = steps.findIndex((step) => step.status === 'error')
  if (error !== -1) return error
  for (let index = steps.length - 1; index >= 0; index -= 1) {
    if (steps[index]?.status !== 'pending') return index
  }
  return steps.length > 0 ? 0 : -1
}

export function buildStepsWindow(steps: StepProgressItem[]): StepProgressItem[] {
  const tracked = trackedSteps(steps)
  if (tracked.length === 0) return []
  const anchor = findAnchorIndex(tracked)
  return tracked.slice(anchor, anchor + WINDOW_LIMIT)
}

export function buildLaunchDial(
  steps: StepProgressItem[],
  progress: number,
): LaunchDialState {
  const tracked = trackedSteps(steps)
  const fraction = clamp(clamp(progress, 0, 100) / 100, 0, 1)
  const percent = clamp(Math.round(fraction * 100), 0, 100)
  const total = tracked.length
  const done = tracked.filter((step) => step.status === 'done').length
  const active = tracked.find((step) => step.status === 'active')
  const last = tracked[tracked.length - 1]
  const currentId = active?.key ?? ''
  const currentProgress = active !== undefined && active.total > 0
    ? `${active.current} из ${active.total}`
    : ''
  const logLine = active?.detail ?? ''
  const isLaunchingGame = active !== undefined && last !== undefined && active.key === last.key

  return {
    fraction,
    percent,
    total,
    done,
    countLabel: `${done} из ${total}`,
    title: isLaunchingGame ? LAUNCHING_TITLE : PREPARING_TITLE,
    isLaunchingGame,
    currentId,
    currentLabel: active?.label ?? '',
    currentProgress,
    logLine,
    steps: buildStepsWindow(steps),
  }
}
