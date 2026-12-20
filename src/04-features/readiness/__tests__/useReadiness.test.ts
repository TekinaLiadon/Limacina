import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  assert,
  asyncModelRun,
  asyncProperty,
  boolean,
  commands,
  constant,
  nat,
  scheduler,
  tuple,
  type AsyncCommand,
} from 'fast-check'
import { createPinia, setActivePinia } from 'pinia'
import { flushPromises } from '@vue/test-utils'
import { nextTick } from 'vue'
import { useCoreStore } from '@/05-entities'
import type {
  LaunchReadiness,
  ReadinessNode,
} from '@/06-shared'

import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig } from '@/test-support/projectScope'
import { withSetup } from '@/test-support/withSetup'
import type { ReadinessApi, ReadinessNodes } from '../useReadiness'

const api = vi.hoisted(() => ({
  getLaunchReadiness: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  getLaunchReadiness: api.getLaunchReadiness,
}))

interface Deferred<T> {
  promise: Promise<T>
  resolve: (value: T) => void
  reject: (reason?: unknown) => void
}

const deferred = <T>(): Deferred<T> => {
  let resolve: (value: T) => void = () => {}
  let reject: (reason?: unknown) => void = () => {}
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

const node = (state: ReadinessNode['state'], reason: string | null = null): ReadinessNode => ({ state, reason })

const readinessAnswer = (
  project: string,
  java: ReadinessNode = node('ready'),
  files: ReadinessNode = node('ready'),
  mods: ReadinessNode = node('ready'),
): LaunchReadiness => ({ project, java, files, mods })

interface ReadinessHarness {
  readiness: ReadinessApi
  coreStore: ReturnType<typeof useCoreStore>
  unmount: () => void
}

const mountReadiness = async (project = 'Cordelia'): Promise<ReadinessHarness> => {
  const pinia = createPinia()
  setActivePinia(pinia)
  const coreStore = useCoreStore()
  seedProjectConfig(coreStore, makeProjectConfig({ projectName: project }))
  const { useReadiness } = await import('../useReadiness')
  const { result, unmount } = withSetup(() => useReadiness(), [pinia])
  await nextTick()
  return { readiness: result, coreStore, unmount }
}

interface ReadinessSnapshot {
  nodes: ReadinessNodes | null
  isChecking: boolean
  errorMessage: string
}

const copyNodes = (nodes: ReadinessNodes | null): ReadinessNodes | null =>
  nodes === null
    ? null
    : {
        java: { ...nodes.java },
        files: { ...nodes.files },
        mods: { ...nodes.mods },
      }

const snapshot = (readiness: ReadinessApi): ReadinessSnapshot => ({
  nodes: copyNodes(readiness.nodes.value),
  isChecking: readiness.isChecking.value,
  errorMessage: readiness.errorMessage.value,
})

const resetApi = (): void => {
  api.getLaunchReadiness.mockReset()
  api.getLaunchReadiness.mockImplementation(() => new Promise<LaunchReadiness>(() => {}))
}

beforeEach(() => {
  vi.resetModules()
  resetApi()
  vi.spyOn(console, 'error').mockImplementation(() => {})
})

afterEach(() => {
  vi.restoreAllMocks()
})

describe('useReadiness', () => {
  it('TC-46: runs the check on mount and fills the nodes from the answer', async () => {
    const response = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(response.promise)
    const { readiness, unmount } = await mountReadiness('Cordelia')

    expect(api.getLaunchReadiness).toHaveBeenCalledTimes(1)
    expect(readiness.isChecking.value).toBe(true)

    response.resolve(
      readinessAnswer('Cordelia', node('ready'), node('not_ready', 'Файлы не установлены'), node('ready')),
    )
    await flushPromises()

    expect(readiness.isChecking.value).toBe(false)
    expect(readiness.nodes.value).toEqual({
      java: node('ready'),
      files: node('not_ready', 'Файлы не установлены'),
      mods: node('ready'),
    })
    expect(readiness.errorMessage.value).toBe('')
    unmount()
  })

  it('TC-46: a project switch resets the ring to checking and runs the check for the new project', async () => {
    const first = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(first.promise)
    const { readiness, coreStore, unmount } = await mountReadiness('Cordelia')
    first.resolve(readinessAnswer('Cordelia', node('ready', 'cordelia-java')))
    await flushPromises()
    expect(readiness.nodes.value).not.toBeNull()

    const second = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(second.promise)
    seedProjectConfig(coreStore, makeProjectConfig({ projectName: 'Sunhaven' }))
    await nextTick()
    await flushPromises()

    expect(api.getLaunchReadiness).toHaveBeenCalledTimes(2)
    expect(readiness.isChecking.value).toBe(true)
    expect(readiness.nodes.value).toBeNull()

    second.resolve(readinessAnswer('Sunhaven', node('ready', 'sunhaven-java')))
    await flushPromises()

    expect(readiness.isChecking.value).toBe(false)
    expect(readiness.nodes.value).toEqual({
      java: node('ready', 'sunhaven-java'),
      files: node('ready'),
      mods: node('ready'),
    })
    unmount()
  })

  it('TC-50: a second check while the first one runs does not call the wrapper again', async () => {
    const first = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(first.promise)
    const { readiness, unmount } = await mountReadiness('Cordelia')

    void readiness.check()
    await flushPromises()
    expect(api.getLaunchReadiness).toHaveBeenCalledTimes(1)

    first.resolve(readinessAnswer('Cordelia'))
    await flushPromises()
    expect(readiness.isChecking.value).toBe(false)

    void readiness.check()
    await flushPromises()
    expect(api.getLaunchReadiness).toHaveBeenCalledTimes(2)
    unmount()
  })

  it('TC-50: a late answer for the previous project is discarded', async () => {
    const first = deferred<LaunchReadiness>()
    const second = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise)
    const { readiness, coreStore, unmount } = await mountReadiness('Cordelia')

    seedProjectConfig(coreStore, makeProjectConfig({ projectName: 'Sunhaven' }))
    await nextTick()
    await flushPromises()
    expect(api.getLaunchReadiness).toHaveBeenCalledTimes(2)

    first.resolve(readinessAnswer('Cordelia', node('not_ready', 'cordelia-java')))
    await flushPromises()

    expect(readiness.nodes.value).toBeNull()
    expect(readiness.isChecking.value).toBe(true)

    second.resolve(readinessAnswer('Sunhaven', node('ready', 'sunhaven-java')))
    await flushPromises()

    expect(readiness.nodes.value).toEqual({
      java: node('ready', 'sunhaven-java'),
      files: node('ready'),
      mods: node('ready'),
    })
    unmount()
  })

  it('TC-46: a failed call goes to errorMessage and keeps the nodes', async () => {
    const first = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(first.promise)
    const { readiness, unmount } = await mountReadiness('Cordelia')
    first.resolve(readinessAnswer('Cordelia', node('ready', 'cordelia-java')))
    await flushPromises()
    const before = copyNodes(readiness.nodes.value)

    api.getLaunchReadiness.mockRejectedValueOnce(new Error('Сервер не ответил'))
    void readiness.check()
    await flushPromises()

    expect(readiness.errorMessage.value).toBe('Сервер не ответил')
    expect(readiness.nodes.value).toEqual(before)
    expect(readiness.isChecking.value).toBe(false)
    unmount()
  })

  it('TC-46: a node in the error state is not a call error', async () => {
    const first = deferred<LaunchReadiness>()
    api.getLaunchReadiness.mockReturnValueOnce(first.promise)
    const { readiness, unmount } = await mountReadiness('Cordelia')
    first.resolve(
      readinessAnswer('Cordelia', node('ready'), node('not_ready', 'Файлы не установлены'), node('error', 'Нет ответа за 5 секунд')),
    )
    await flushPromises()

    expect(readiness.errorMessage.value).toBe('')
    expect(readiness.nodes.value?.mods).toEqual(node('error', 'Нет ответа за 5 секунд'))
    unmount()
  })
})

describe('useReadiness invariants', () => {
  it('INV-257-1: an answer for a project that is no longer current changes nothing', async () => {
    await assert(
      asyncProperty(scheduler(), async (sched) => {
        vi.resetModules()
        const pinia = createPinia()
        setActivePinia(pinia)
        resetApi()

        const alpha = deferred<LaunchReadiness>()
        const beta = deferred<LaunchReadiness>()
        const scheduledAlpha = sched.schedule(alpha.promise)
        const scheduledBeta = sched.schedule(beta.promise)
        api.getLaunchReadiness.mockReturnValueOnce(scheduledAlpha).mockReturnValueOnce(scheduledBeta)

        const coreStore = useCoreStore()
        seedProjectConfig(coreStore, makeProjectConfig({ projectName: 'Alpha' }))
        const { useReadiness } = await import('../useReadiness')
        const { result, unmount } = withSetup(() => useReadiness(), [pinia])
        await nextTick()
        expect(api.getLaunchReadiness).toHaveBeenCalledTimes(1)

        seedProjectConfig(coreStore, makeProjectConfig({ projectName: 'Beta' }))
        await nextTick()
        await flushPromises()
        expect(api.getLaunchReadiness).toHaveBeenCalledTimes(2)

        const delivered: string[] = []
        void scheduledAlpha.then((answer) => {
          delivered.push(answer.project)
        })
        void scheduledBeta.then((answer) => {
          delivered.push(answer.project)
        })

        alpha.resolve(readinessAnswer('Alpha', node('not_ready', 'alpha-java')))
        beta.resolve(readinessAnswer('Beta', node('ready', 'beta-java')))

        let previous = snapshot(result)
        for (let step = 0; step < 2; step++) {
          await sched.waitOne()
          await flushPromises()
          const current = snapshot(result)
          if (delivered[delivered.length - 1] === 'Alpha') {
            expect(current).toEqual(previous)
          }
          previous = current
        }

        expect(result.nodes.value).toEqual({
          java: node('ready', 'beta-java'),
          files: node('ready'),
          mods: node('ready'),
        })

        const foreign = deferred<LaunchReadiness>()
        api.getLaunchReadiness.mockReturnValueOnce(sched.schedule(foreign.promise))
        void result.check()
        await flushPromises()
        const beforeForeign = snapshot(result)
        expect(beforeForeign.isChecking).toBe(true)

        foreign.resolve(readinessAnswer('Alpha', node('ready', 'foreign-java')))
        await sched.waitOne()
        await flushPromises()

        expect(snapshot(result)).toEqual(beforeForeign)
        unmount()
      }),
      { numRuns: 30 },
    )
  })

  it('INV-257-2: a repeated check while one is running does not add a request', async () => {
    interface ReadinessModel {
      busy: boolean
      pending: number
      currentProject: string
    }

    interface ReadinessReal {
      readiness: ReadinessApi
      coreStore: ReturnType<typeof useCoreStore>
      pending: Deferred<LaunchReadiness>[]
      projects: string[]
    }

    const projects = ['Cordelia', 'Sunhaven', 'Aurora']

    const checkCommand = (): AsyncCommand<ReadinessModel, ReadinessReal> => ({
      check: (): boolean => true,
      run: async (model, real): Promise<void> => {
        const before = api.getLaunchReadiness.mock.calls.length
        void real.readiness.check()
        await flushPromises()
        if (model.busy) {
          expect(api.getLaunchReadiness.mock.calls.length).toBe(before)
        } else {
          expect(api.getLaunchReadiness.mock.calls.length).toBe(before + 1)
          model.busy = true
        }
        model.pending = real.pending.length
      },
      toString: (): string => 'check',
    })

    const respondCommand = (target: number, stale: boolean): AsyncCommand<ReadinessModel, ReadinessReal> => ({
      check: (model): boolean => model.pending > 0,
      run: async (model, real): Promise<void> => {
        const index = target % real.pending.length
        const [response] = real.pending.splice(index, 1)
        const project = stale ? `${model.currentProject}-old` : model.currentProject
        response?.resolve(readinessAnswer(project))
        await flushPromises()
        if (index === real.pending.length) model.busy = false
        model.pending = real.pending.length
      },
      toString: (): string => `respond(${target}, ${stale})`,
    })

    const switchProjectCommand = (): AsyncCommand<ReadinessModel, ReadinessReal> => ({
      check: (): boolean => true,
      run: async (model, real): Promise<void> => {
        const nextIndex = (real.projects.indexOf(model.currentProject) + 1) % real.projects.length
        const nextProject = real.projects[nextIndex] ?? real.projects[0] ?? ''
        const before = real.pending.length
        seedProjectConfig(real.coreStore, makeProjectConfig({ projectName: nextProject }))
        await nextTick()
        await flushPromises()
        expect(real.pending.length).toBe(before + 1)
        model.currentProject = nextProject
        model.busy = true
        model.pending = real.pending.length
      },
      toString: (): string => 'switch-project',
    })

    const commandArbitrary = commands(
      [
        constant(checkCommand()),
        tuple(nat(), boolean()).map(([target, stale]) => respondCommand(target, stale)),
        constant(switchProjectCommand()),
      ],
      { maxCommands: 12 },
    )

    await assert(
      asyncProperty(commandArbitrary, async (generatedCommands) => {
        vi.resetModules()
        const pinia = createPinia()
        setActivePinia(pinia)
        api.getLaunchReadiness.mockReset()

        const pending: Deferred<LaunchReadiness>[] = []
        api.getLaunchReadiness.mockImplementation(() => {
          const response = deferred<LaunchReadiness>()
          pending.push(response)
          return response.promise
        })

        const coreStore = useCoreStore()
        const [firstProject = ''] = projects
        seedProjectConfig(coreStore, makeProjectConfig({ projectName: firstProject }))
        const { useReadiness } = await import('../useReadiness')
        const { result, unmount } = withSetup(() => useReadiness(), [pinia])
        await nextTick()
        await flushPromises()

        const model: ReadinessModel = { busy: true, pending: pending.length, currentProject: firstProject }
        const real: ReadinessReal = { readiness: result, coreStore, pending, projects }
        await asyncModelRun(() => ({ model, real }), generatedCommands)
        unmount()
      }),
      { numRuns: 20 },
    )
  })
})
