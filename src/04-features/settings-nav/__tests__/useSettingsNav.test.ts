import { describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useAccountsStore, useCoreStore, useProjectSettingsStore } from '@/05-entities'
import { useSettingsNav } from '../useSettingsNav'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

const setupNav = (): ReturnType<typeof useSettingsNav> => useSettingsNav()

describe('useSettingsNav', () => {
  it('keeps the launcher entry always available for a ready project', () => {
    setActivePinia(createPinia())
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    core.setProjectConfig(makeProjectConfig())
    useAccountsStore().session = { uuid: 'u-1', username: 'user' }

    const items = setupNav().items.value

    expect(items.map((item) => item.key)).toEqual([
      'launcher',
      'project',
      'game',
      'account',
      'skin',
      'model',
    ])
    expect(items.every((item) => item.isAvailable && item.reason === '')).toBe(true)
  })

  it('keeps Проект available and blocks only auth-dependent entries while the project is uninitialized', () => {
    setActivePinia(createPinia())
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    core.setProjectConfig(makeProjectConfig({ initialized: false }))

    const items = setupNav().items.value

    const blocked = items.filter((item) => !item.isAvailable)
    expect(blocked.map((item) => item.key)).toEqual(['account'])
    expect(blocked.every((item) => item.reason === 'Проект ещё не инициализирован')).toBe(true)
    expect(items.find((item) => item.key === 'skin')?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'model')?.isAvailable).toBe(true)
    const project = items.find((item) => item.key === 'project')
    expect(project?.isAvailable).toBe(true)
    expect(project?.reason).toBe('')
    expect(items[0]?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'game')?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'game')?.reason).toBe('')
  })

  it('hides the account entry for an offline project', () => {
    setActivePinia(createPinia())
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    core.setProjectConfig(makeProjectConfig({ online: false }))

    const items = setupNav().items.value
    const account = items.find((item) => item.key === 'account')

    expect(account?.isAvailable).toBe(false)
    expect(account?.reason).toBe('Недоступно в офлайн-режиме')
    expect(items.find((item) => item.key === 'skin')?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'model')?.isAvailable).toBe(true)
  })

  it('blocks auth-dependent entries while the load failed but keeps Проект available', () => {
    setActivePinia(createPinia())
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    useProjectSettingsStore().applyError('proj', 'Не удалось загрузить')

    const items = setupNav().items.value

    const blocked = items.filter((item) => !item.isAvailable)
    expect(blocked.map((item) => item.key)).toEqual(['account'])
    expect(blocked.every((item) => item.reason === 'Не удалось загрузить настройки проекта')).toBe(true)
    expect(items.find((item) => item.key === 'skin')?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'model')?.isAvailable).toBe(true)
    const project = items.find((item) => item.key === 'project')
    expect(project?.isAvailable).toBe(true)
    expect(project?.reason).toBe('')
    expect(items[0]?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'game')?.isAvailable).toBe(true)
  })

  it('requires authorization for the auth-gated entries', () => {
    setActivePinia(createPinia())
    const core = useCoreStore()
    setProjectScope(core, 'proj')
    core.setProjectConfig(makeProjectConfig())

    const items = setupNav().items.value
    const blocked = items.filter((item) => !item.isAvailable)

    expect(blocked.map((item) => item.key)).toEqual(['account'])
    expect(blocked.every((item) => item.reason === 'Требуется авторизация')).toBe(true)
    expect(items.find((item) => item.key === 'skin')?.isAvailable).toBe(true)
    expect(items.find((item) => item.key === 'model')?.isAvailable).toBe(true)
  })
})
