import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { nextTick, ref, type Ref } from 'vue'
import {
  array,
  assert as fcAssert,
  asyncProperty,
  boolean,
  integer,
  tuple,
} from 'fast-check'
import { createBackoffPoller } from '../createBackoffPoller'
import { withSetup } from '@/test-support/withSetup'

const OK_INTERVAL_MS = 1_000
const MAX_INTERVAL_MS = 8_000

interface HarnessOptions {
  failureThreshold?: number
}

interface Harness {
  project: Ref<string | null>
  poller: { startSync: () => void; stop: () => void }
  fetch: Mock<(name: string) => Promise<string>>
  applySuccess: Mock<(result: string) => void>
  applyError: Mock<() => void>
  applyIdle: Mock<() => void>
  onFailureStreak: Mock<() => void>
  state: { shouldPollFlag: boolean }
}

const flushJobs = async (): Promise<void> => {
  await vi.advanceTimersByTimeAsync(0)
}

function setupHarness(options: HarnessOptions = {}): Harness {
  const project = ref<string | null>(null)
  const fetch = vi.fn<(name: string) => Promise<string>>()
  const applySuccess = vi.fn<(result: string) => void>()
  const applyError = vi.fn<() => void>()
  const applyIdle = vi.fn<() => void>()
  const onFailureStreak = vi.fn<() => void>()
  const state = { shouldPollFlag: true }

  const config: Parameters<typeof createBackoffPoller<string>>[0] = {
    okIntervalMs: OK_INTERVAL_MS,
    maxIntervalMs: MAX_INTERVAL_MS,
    watchSource: () => project.value,
    isWatched: () => project.value !== null,
    shouldPoll: () => state.shouldPollFlag,
    fetch: () => fetch(project.value ?? ''),
    applySuccess,
    applyError,
    applyIdle,
    onFailureStreak,
  }
  if (options.failureThreshold !== undefined) config.failureThreshold = options.failureThreshold
  const poller = createBackoffPoller<string>(config)
  poller.startSync()

  return { project, poller, fetch, applySuccess, applyError, applyIdle, onFailureStreak, state }
}

interface ScheduledTimer {
  handler: TimerHandler
  delay: number
}

async function flushMicrotasks(): Promise<void> {
  for (let turn = 0; turn < 16; turn += 1) {
    await Promise.resolve()
  }
}

async function collectScheduledDelays(
  okIntervalMs: number,
  maxIntervalMs: number,
  outcomes: readonly boolean[],
): Promise<number[]> {
  const project = ref<string | null>('proj')
  const scheduled: ScheduledTimer[] = []
  let nextTimerId = 1
  let cycle = 0
  const timeoutSpy = vi.spyOn(globalThis, 'setTimeout').mockImplementation(((
    handler: TimerHandler,
    timeout?: number,
  ) => {
    scheduled.push({ handler, delay: timeout ?? 0 })
    nextTimerId += 1
    return nextTimerId as unknown as ReturnType<typeof setTimeout>
  }) as unknown as typeof setTimeout)
  const clearTimeoutSpy = vi
    .spyOn(globalThis, 'clearTimeout')
    .mockImplementation(() => {})
  const poller = createBackoffPoller<boolean>({
    okIntervalMs,
    maxIntervalMs,
    watchSource: () => project.value,
    isWatched: () => true,
    fetch: () => {
      const outcome = outcomes[Math.min(cycle, outcomes.length - 1)] ?? false
      cycle += 1
      return outcome ? Promise.resolve(true) : Promise.reject(new Error('down'))
    },
    applySuccess: () => {},
    applyError: () => {},
    applyIdle: () => {},
  })
  try {
    poller.startSync()
    await flushMicrotasks()
    for (let index = 1; index < outcomes.length; index += 1) {
      const timer = scheduled[scheduled.length - 1]
      if (timer === undefined) throw new Error('таймер опроса не запланирован')
      if (typeof timer.handler === 'function') timer.handler()
      await flushMicrotasks()
    }
    return scheduled.map((timer) => timer.delay)
  } finally {
    poller.stop()
    timeoutSpy.mockRestore()
    clearTimeoutSpy.mockRestore()
    vi.clearAllTimers()
  }
}

describe('createBackoffPoller', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.spyOn(console, 'error').mockImplementation(() => {})
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.restoreAllMocks()
  })

  it('polls immediately when a watched value appears', async () => {
    const harness = setupHarness()
    harness.fetch.mockResolvedValue('ok')

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()

    expect(harness.fetch).toHaveBeenCalledTimes(1)
    expect(harness.applySuccess).toHaveBeenCalledWith('ok')
    expect(harness.applyError).not.toHaveBeenCalled()
  })

  it('polls immediately when the watched value is already set at startSync', async () => {
    const project = ref<string | null>('proj')
    const fetch = vi.fn<(name: string) => Promise<string>>()
    const applySuccess = vi.fn<(result: string) => void>()
    const applyIdle = vi.fn<() => void>()
    fetch.mockResolvedValue('ok')

    createBackoffPoller<string>({
      okIntervalMs: OK_INTERVAL_MS,
      maxIntervalMs: MAX_INTERVAL_MS,
      watchSource: () => project.value,
      isWatched: () => project.value !== null,
      fetch: () => fetch(project.value ?? ''),
      applySuccess,
      applyIdle,
    }).startSync()
    await flushJobs()

    expect(fetch).toHaveBeenCalledTimes(1)
    expect(applySuccess).toHaveBeenCalledWith('ok')
    expect(applyIdle).not.toHaveBeenCalled()

    project.value = 'proj-2'
    await nextTick()
    await flushJobs()
    expect(fetch).toHaveBeenCalledTimes(2)
  })

  it('applies idle once when the watched value is unset at startSync', async () => {
    const project = ref<string | null>(null)
    const fetch = vi.fn<(name: string) => Promise<string>>()
    const applyIdle = vi.fn<() => void>()

    createBackoffPoller<string>({
      okIntervalMs: OK_INTERVAL_MS,
      maxIntervalMs: MAX_INTERVAL_MS,
      watchSource: () => project.value,
      isWatched: () => project.value !== null,
      fetch: () => fetch(project.value ?? ''),
      applySuccess: vi.fn<() => void>(),
      applyIdle,
    }).startSync()
    await flushJobs()

    expect(applyIdle).toHaveBeenCalledTimes(1)
    expect(fetch).not.toHaveBeenCalled()
  })

  it('задержка не убывает на серии ошибок и ограничена maxIntervalMs', async () => {
    await fcAssert(
      asyncProperty(
        tuple(
          integer({ min: 0, max: 5_000 }),
          integer({ min: 0, max: 5_000 }),
          array(boolean(), { minLength: 1, maxLength: 8 }),
        ),
        async ([okIntervalMs, maxIntervalMs, outcomes]) => {
          const delays = await collectScheduledDelays(okIntervalMs, maxIntervalMs, outcomes)
          expect(delays).toHaveLength(outcomes.length)
          const initial = Math.min(okIntervalMs, maxIntervalMs)
          const expected: number[] = []
          let current = initial
          outcomes.forEach((success, index) => {
            if (success) {
              current = initial
            } else {
              if (index > 0 && outcomes[index - 1] === false) {
                const previous = delays[index - 1]
                const delay = delays[index]
                if (previous !== undefined && delay !== undefined) {
                  expect(delay).toBeGreaterThanOrEqual(previous)
                }
              }
              current = Math.min(current * 2, maxIntervalMs)
            }
            expected.push(current)
          })
          for (const delay of delays) {
            expect(delay).toBeGreaterThanOrEqual(0)
            expect(delay).toBeLessThanOrEqual(maxIntervalMs)
          }
          expect(delays).toEqual(expected)
        },
      ),
      { numRuns: 25 },
    )
  })

  it('stops the pending chain and applies idle when the value stops being watched', async () => {
    const harness = setupHarness()
    harness.fetch.mockResolvedValue('ok')

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    harness.project.value = null
    await nextTick()
    await flushJobs()
    expect(harness.applyIdle).toHaveBeenCalled()

    await vi.advanceTimersByTimeAsync(MAX_INTERVAL_MS * 2)
    expect(harness.fetch).toHaveBeenCalledTimes(1)
  })

  it('doubles the delay after consecutive failures up to the cap', async () => {
    const harness = setupHarness()
    harness.fetch.mockRejectedValue(new Error('down'))

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2 - 1)
    expect(harness.fetch).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(harness.fetch).toHaveBeenCalledTimes(2)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 4 - 1)
    expect(harness.fetch).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(harness.fetch).toHaveBeenCalledTimes(3)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 8 - 1)
    expect(harness.fetch).toHaveBeenCalledTimes(3)
    await vi.advanceTimersByTimeAsync(1)
    expect(harness.fetch).toHaveBeenCalledTimes(4)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 8)
    expect(harness.fetch).toHaveBeenCalledTimes(5)
  })

  it('resets the backoff after a success', async () => {
    const harness = setupHarness()
    harness.fetch.mockRejectedValueOnce(new Error('down'))
    harness.fetch.mockResolvedValue('ok')

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(harness.fetch).toHaveBeenCalledTimes(2)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS - 1)
    expect(harness.fetch).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(harness.fetch).toHaveBeenCalledTimes(3)
  })

  it('applies errors and keeps polling after failures', async () => {
    const harness = setupHarness()
    harness.fetch.mockRejectedValue(new Error('down'))

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()

    expect(harness.applyError).toHaveBeenCalledTimes(1)
    expect(harness.applySuccess).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(harness.applyError).toHaveBeenCalledTimes(2)
  })

  it('passes the fetch failure to applyError', async () => {
    const harness = setupHarness()
    const cause = new Error('dns down')
    harness.fetch.mockRejectedValue(cause)

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()

    expect(harness.applyError).toHaveBeenCalledWith(cause)
  })

  it('fires the failure streak callback once per threshold crossing', async () => {
    const harness = setupHarness({ failureThreshold: 3 })
    harness.fetch.mockRejectedValue(new Error('down'))

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.onFailureStreak).not.toHaveBeenCalled()

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(harness.onFailureStreak).not.toHaveBeenCalled()

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 4)
    expect(harness.onFailureStreak).toHaveBeenCalledTimes(1)
  })

  it('does not fire the streak callback without a threshold', async () => {
    const harness = setupHarness()
    harness.fetch.mockRejectedValue(new Error('down'))

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    await vi.advanceTimersByTimeAsync(MAX_INTERVAL_MS * 3)

    expect(harness.onFailureStreak).not.toHaveBeenCalled()
  })

  it('discards a stale in-flight result after a watched switch', async () => {
    const harness = setupHarness()
    let resolveFirst: (value: string) => void = () => {}
    harness.fetch.mockImplementationOnce(
      () =>
        new Promise<string>((resolve) => {
          resolveFirst = resolve
        }),
    )
    harness.fetch.mockResolvedValue('ok-b')

    harness.project.value = 'proj-a'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    harness.project.value = 'proj-b'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(2)

    resolveFirst('stale-a')
    await flushJobs()

    expect(harness.applySuccess).toHaveBeenCalledTimes(1)
    expect(harness.applySuccess).toHaveBeenCalledWith('ok-b')
  })

  it('skips cycles while shouldPoll returns false and resumes afterwards', async () => {
    const harness = setupHarness()
    harness.state.shouldPollFlag = false
    harness.fetch.mockResolvedValue('ok')

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).not.toHaveBeenCalled()

    harness.project.value = 'proj-2'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).not.toHaveBeenCalled()

    harness.state.shouldPollFlag = true
    harness.project.value = 'proj-3'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)
    expect(harness.applySuccess).toHaveBeenCalledWith('ok')
  })

  it('resumes polling when shouldPoll flips to true without a watch change', async () => {
    const harness = setupHarness()
    harness.state.shouldPollFlag = false
    harness.fetch.mockResolvedValue('ok')

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).not.toHaveBeenCalled()

    harness.state.shouldPollFlag = true
    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS)
    await flushJobs()

    expect(harness.fetch).toHaveBeenCalledTimes(1)
    expect(harness.applySuccess).toHaveBeenCalledWith('ok')
  })

  it('resets the backoff and applies idle while shouldPoll pauses the chain', async () => {
    const harness = setupHarness()
    harness.fetch.mockRejectedValue(new Error('down'))

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(harness.fetch).toHaveBeenCalledTimes(2)

    harness.state.shouldPollFlag = false
    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 4)
    expect(harness.fetch).toHaveBeenCalledTimes(2)
    expect(harness.applyIdle).toHaveBeenCalledTimes(2)

    harness.state.shouldPollFlag = true
    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS)
    expect(harness.fetch).toHaveBeenCalledTimes(3)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2 - 1)
    expect(harness.fetch).toHaveBeenCalledTimes(3)
    await vi.advanceTimersByTimeAsync(1)
    expect(harness.fetch).toHaveBeenCalledTimes(4)
  })

  it('keeps polling when applyError throws', async () => {
    const harness = setupHarness()
    harness.fetch.mockRejectedValue(new Error('down'))
    harness.applyError.mockImplementation(() => {
      throw new Error('broken subscriber')
    })

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(harness.fetch).toHaveBeenCalledTimes(2)
    expect(harness.applyError).toHaveBeenCalledTimes(2)
  })

  it('keeps polling when the success callback throws', async () => {
    const harness = setupHarness()
    harness.fetch.mockResolvedValue('ok')
    harness.applySuccess.mockImplementation(() => {
      throw new Error('broken subscriber')
    })

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS)
    expect(harness.fetch).toHaveBeenCalledTimes(2)
  })

  it('keeps polling when the failure streak callback throws', async () => {
    const harness = setupHarness({ failureThreshold: 1 })
    harness.fetch.mockRejectedValue(new Error('down'))
    harness.onFailureStreak.mockImplementation(() => {
      throw new Error('broken handler')
    })

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)
    expect(harness.onFailureStreak).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(OK_INTERVAL_MS * 2)
    expect(harness.fetch).toHaveBeenCalledTimes(2)
    expect(harness.onFailureStreak).toHaveBeenCalledTimes(2)
  })

  it('stops the chain and the project watch on stop and allows restart', async () => {
    const harness = setupHarness()
    harness.fetch.mockResolvedValue('ok')

    harness.project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    harness.poller.stop()
    await vi.advanceTimersByTimeAsync(MAX_INTERVAL_MS * 3)
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    harness.project.value = 'proj-2'
    await nextTick()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(1)

    harness.poller.startSync()
    await flushJobs()
    expect(harness.fetch).toHaveBeenCalledTimes(2)
  })

  it('discards an in-flight result when stop lands mid-cycle', async () => {
    const project = ref<string | null>('proj')
    const fetch = vi.fn<(name: string) => Promise<string>>()
    const applySuccess = vi.fn<(result: string) => void>()
    let releaseFetch: (value: string) => void = () => {}
    fetch.mockImplementation(
      () =>
        new Promise<string>((resolve) => {
          releaseFetch = resolve
        }),
    )

    const poller = createBackoffPoller<string>({
      okIntervalMs: OK_INTERVAL_MS,
      maxIntervalMs: MAX_INTERVAL_MS,
      watchSource: () => project.value,
      isWatched: () => project.value !== null,
      fetch: () => fetch(project.value ?? ''),
      applySuccess,
      applyIdle: vi.fn<() => void>(),
    })
    poller.startSync()
    await flushJobs()
    expect(fetch).toHaveBeenCalledTimes(1)

    poller.stop()
    releaseFetch('late')
    await flushJobs()
    await vi.advanceTimersByTimeAsync(MAX_INTERVAL_MS * 3)

    expect(applySuccess).not.toHaveBeenCalled()
    expect(fetch).toHaveBeenCalledTimes(1)
  })

  it('stops automatically when the caller scope disposes', async () => {
    const project = ref<string | null>(null)
    const fetch = vi.fn<(name: string) => Promise<string>>()
    const applySuccess = vi.fn<(result: string) => void>()
    fetch.mockResolvedValue('ok')

    const poller = createBackoffPoller<string>({
      okIntervalMs: OK_INTERVAL_MS,
      maxIntervalMs: MAX_INTERVAL_MS,
      watchSource: () => project.value,
      isWatched: () => project.value !== null,
      fetch: () => fetch(project.value ?? ''),
      applySuccess,
      applyIdle: vi.fn<() => void>(),
    })
    const { unmount } = withSetup((): void => {
      poller.startSync()
    })

    project.value = 'proj'
    await nextTick()
    await flushJobs()
    expect(fetch).toHaveBeenCalledTimes(1)

    unmount()
    await vi.advanceTimersByTimeAsync(MAX_INTERVAL_MS * 3)
    expect(fetch).toHaveBeenCalledTimes(1)

    project.value = 'proj-2'
    await nextTick()
    await flushJobs()
    expect(fetch).toHaveBeenCalledTimes(1)
  })
})
