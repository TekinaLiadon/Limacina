import { describe, expect, it } from 'vitest'
import type { ProjectConfig, ServerStatus } from '@/06-shared'
import { makeProjectConfig } from '@/test-support/fixtures'
import type { ReadinessNodes } from '../useReadiness'
import { buildReadinessModel, type ReadinessSources } from '../readinessModel'

const serverStatus: ServerStatus = { online: 38, max: 100, version: '1.21.4' }

const nodes = (overrides: Partial<ReadinessNodes> = {}): ReadinessNodes => ({
  java: { state: 'ready', reason: null },
  files: { state: 'ready', reason: null },
  mods: { state: 'ready', reason: null },
  ...overrides,
})

const sources = (overrides: Partial<ReadinessSources> = {}): ReadinessSources => ({
  isServerBuild: true,
  isOfflineProject: false,
  isServerOffline: false,
  isServerReachable: true,
  serverStatus,
  projectConfig: makeProjectConfig({ online: true }),
  nodes: nodes(),
  isChecking: false,
  errorMessage: '',
  ...overrides,
})

const nodeById = (model: ReturnType<typeof buildReadinessModel>, id: string) =>
  model.nodes.find((node) => node.id === id)

describe('buildReadinessModel', () => {
  it('assembles the four ring nodes in the canonical order', () => {
    const model = buildReadinessModel(sources())

    expect(model.nodes.map((node) => node.id)).toEqual(['server', 'java', 'files', 'mods'])
    expect(model.nodes.every((node) => node.state === 'ready' && node.isLit)).toBe(true)
    expect(nodeById(model, 'server')?.label).toBe('Сервер онлайн')
    expect(nodeById(model, 'java')?.label).toBe('Java готова')
    expect(nodeById(model, 'files')?.label).toBe('Файлы на месте')
    expect(nodeById(model, 'mods')?.label).toBe('Моды проверены')
  })

  it('marks the server as not needed for offline builds and offline projects', () => {
    expect(nodeById(buildReadinessModel(sources({ isServerBuild: false })), 'server')?.state).toBe('not_needed')
    expect(
      nodeById(buildReadinessModel(sources({ isOfflineProject: true, projectConfig: makeProjectConfig({ online: false }) })), 'server')?.state,
    ).toBe('not_needed')
  })

  it('maps an unreachable server to a not-ready error node and an unknown reachability to checking', () => {
    const offline = buildReadinessModel(sources({ isServerOffline: true, isServerReachable: false }))
    expect(nodeById(offline, 'server')).toMatchObject({ state: 'not_ready', reason: 'Сервер недоступен', tone: 'error' })

    const unknown = buildReadinessModel(sources({ isServerReachable: null }))
    expect(nodeById(unknown, 'server')?.state).toBe('checking')
  })

  it('shows checking on the readiness nodes while the check is running', () => {
    const model = buildReadinessModel(sources({
      isChecking: true,
      nodes: nodes({
        java: { state: 'ready', reason: null },
        files: { state: 'not_ready', reason: 'Файлы не установлены' },
      }),
    }))

    expect(nodeById(model, 'java')?.state).toBe('checking')
    expect(nodeById(model, 'files')?.state).toBe('checking')
    expect(nodeById(model, 'mods')?.state).toBe('checking')
    expect(nodeById(model, 'files')?.reason).toBe('')
  })

  it('passes node states and reasons through after the check settles', () => {
    const model = buildReadinessModel(sources({
      nodes: nodes({
        java: { state: 'ready', reason: null },
        files: { state: 'not_ready', reason: 'Файлы не установлены' },
        mods: { state: 'error', reason: 'Нет ответа за 5 секунд' },
      }),
    }))

    expect(nodeById(model, 'files')).toMatchObject({ state: 'not_ready', reason: 'Файлы не установлены', action: 'project-settings' })
    expect(nodeById(model, 'mods')).toMatchObject({ state: 'error', reason: 'Нет ответа за 5 секунд', action: 'project-settings' })
    expect(nodeById(model, 'java')).toMatchObject({ state: 'ready', reason: '', isLit: true })
  })

  it('turns a failed readiness call into error nodes with the call reason when no nodes were loaded', () => {
    const model = buildReadinessModel(sources({
      nodes: null,
      isChecking: false,
      errorMessage: 'IPC недоступен',
    }))

    for (const id of ['java', 'files', 'mods']) {
      expect(nodeById(model, id)).toMatchObject({ state: 'error', reason: 'IPC недоступен' })
    }
  })

  it('falls back to the call error message when a loaded node has no reason', () => {
    const model = buildReadinessModel(sources({
      nodes: nodes({ files: { state: 'error', reason: null } }),
      errorMessage: 'Таймаут',
    }))

    expect(nodeById(model, 'files')).toMatchObject({ state: 'error', reason: 'Таймаут' })
  })

  it('keeps checking without an error when no nodes are loaded yet', () => {
    const model = buildReadinessModel(sources({ nodes: null, isChecking: false }))

    expect(nodeById(model, 'java')).toMatchObject({ state: 'checking', reason: '' })
    expect(nodeById(model, 'files')).toMatchObject({ state: 'checking', reason: '' })
  })

  it('skips the mods node check for a single offline profile with vanilla loader', () => {
    const offlineVanilla: ProjectConfig = makeProjectConfig({ online: false, modLoader: 'vanilla' })
    const model = buildReadinessModel(sources({
      isOfflineProject: true,
      projectConfig: offlineVanilla,
      nodes: null,
      isChecking: true,
    }))

    expect(nodeById(model, 'mods')).toMatchObject({ state: 'not_needed', reason: '', tone: 'muted' })
  })

  it('still checks mods for an online profile even when the loader is vanilla', () => {
    const model = buildReadinessModel(sources({
      projectConfig: makeProjectConfig({ online: true, modLoader: 'vanilla' }),
      nodes: nodes({ mods: { state: 'not_ready', reason: 'Моды не проверены' } }),
    }))

    expect(nodeById(model, 'mods')?.state).toBe('not_ready')
  })
})
