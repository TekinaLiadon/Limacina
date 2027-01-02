import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import HomeToolbar from '../HomeToolbar.vue'
import type { ReadinessRingNode, ServerStatus } from '@/06-shared'

const serverStatus: ServerStatus = { online: 38, max: 100, version: '1.21.4' }

const modsNode = (state: ReadinessRingNode['state'], reason = ''): ReadinessRingNode => ({
  id: 'mods',
  label: 'Моды',
  state,
  reason,
  tone: state === 'ready' ? 'success' : 'muted',
  isLit: state === 'ready',
  action: null,
})

const mountToolbar = (overrides: Record<string, unknown> = {}) =>
  mount(HomeToolbar, {
    props: {
      projectName: 'Cordelia',
      serverStatus,
      modsNode: modsNode('checking'),
      accountName: 'Tekina',
      isRefreshing: false,
      serverOffline: false,
      isSingleProfile: false,
      ...overrides,
    },
  })

describe('HomeToolbar', () => {
  it('shows project, account and server status in one line', () => {
    const wrapper = mountToolbar()

    expect(wrapper.get('.home-toolbar__switch--project').text()).toContain('Cordelia')
    expect(wrapper.get('.home-toolbar__switch--account').text()).toContain('Tekina')
    expect(wrapper.get('.home-toolbar__status').text()).toContain('Сервер онлайн')
    expect(wrapper.get('.home-toolbar__status').text()).toContain('38 игроков')
    expect(wrapper.get('.home-toolbar__cover').attributes('src')).toBeTruthy()
    expect(wrapper.find('.home-toolbar__avatar').exists()).toBe(true)

    wrapper.unmount()
  })

  it('keeps the account pill next to the project group and pushes the server status to the right', () => {
    const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/HomeToolbar.vue'), 'utf-8')

    expect(source).toMatch(/&__group\s*\{[^}]*flex:\s*0 1 auto/s)
    expect(source).toMatch(/&__status\s*\{[^}]*margin-left:\s*auto/s)
  })

  it('falls back to an empty account and offline profile label', () => {
    const wrapper = mountToolbar({ accountName: '', isSingleProfile: true })

    expect(wrapper.get('.home-toolbar__switch--account').text()).toContain('Не выбран')
    expect(wrapper.find('.home-toolbar__avatar').exists()).toBe(false)
    expect(wrapper.get('.home-toolbar__status').text()).toContain('Офлайн профиль')
    expect(wrapper.get('.home-toolbar__status').text()).not.toContain('игрок')

    wrapper.unmount()
  })

  it('emits open menus with the clicked anchor rect and routes refresh/add/readiness actions', async () => {
    const wrapper = mountToolbar({ modsNode: modsNode('not_ready', 'Мод не установлен') })

    await wrapper.get('.home-toolbar__switch--project').trigger('click')
    await wrapper.get('.home-toolbar__switch--account').trigger('click')
    await wrapper.get('.home-toolbar__add').trigger('click')
    await wrapper.get('.home-toolbar__refresh').trigger('click')
    await wrapper.get('.home-toolbar__mods-action').trigger('click')

    expect(wrapper.emitted('open-project')?.[0]?.[0]).toMatchObject({ left: expect.any(Number), bottom: expect.any(Number) })
    expect(wrapper.emitted('open-account')?.[0]?.[0]).toMatchObject({ left: expect.any(Number), bottom: expect.any(Number) })
    expect(wrapper.emitted('add-profile')).toHaveLength(1)
    expect(wrapper.emitted('refresh')).toHaveLength(1)
    expect(wrapper.emitted('readiness-action')).toEqual([['mods']])

    wrapper.unmount()
  })

  it('shows the error status and the mods action only when the mods readiness is not ready', () => {
    const offline = mountToolbar({ serverOffline: true, modsNode: modsNode('error', 'Сервер недоступен') })

    expect(offline.get('.home-toolbar__status').text()).toContain('Сервер недоступен')
    expect(offline.get('.home-toolbar__status').text()).not.toContain('игрок')
    expect(offline.get('.home-toolbar__status').classes()).toContain('home-toolbar__status--error')
    expect(offline.find('.home-toolbar__mods-action').exists()).toBe(true)
    expect(offline.get('.home-toolbar__mods-action').attributes('aria-label')).toContain('Сервер недоступен')
    offline.unmount()

    const ready = mountToolbar({ modsNode: modsNode('ready') })
    expect(ready.find('.home-toolbar__mods-action').exists()).toBe(false)
    ready.unmount()
  })
})
