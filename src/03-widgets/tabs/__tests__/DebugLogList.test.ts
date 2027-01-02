import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import type { ConsoleLog } from '@/06-shared'
import DebugLogList from '../DebugLogList.vue'

class ResizeObserverStub {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
}

const makeLog = (line: string, overrides: Partial<ConsoleLog> = {}): ConsoleLog => ({
  line,
  isError: false,
  session: null,
  ...overrides,
})

const mountList = (overrides: {
  logs?: ConsoleLog[]
  activeLogs?: ConsoleLog[]
  filteredLogs?: ConsoleLog[]
  activeSession?: string | null
} = {}) => {
  const logs = overrides.logs ?? []
  return mount(DebugLogList, {
    props: {
      logs,
      activeLogs: overrides.activeLogs ?? logs,
      filteredLogs: overrides.filteredLogs ?? logs,
      activeSession: overrides.activeSession ?? null,
    },
  })
}

const originalClientHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight')
const originalScrollHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'scrollHeight')

beforeEach((): void => {
  vi.stubGlobal('ResizeObserver', ResizeObserverStub)
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, get: (): number => 400 })
  Object.defineProperty(HTMLElement.prototype, 'scrollHeight', { configurable: true, get: (): number => 1200 })
})

afterEach((): void => {
  vi.unstubAllGlobals()
  if (originalClientHeight === undefined) Reflect.deleteProperty(HTMLElement.prototype, 'clientHeight')
  else Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight)
  if (originalScrollHeight === undefined) Reflect.deleteProperty(HTMLElement.prototype, 'scrollHeight')
  else Object.defineProperty(HTMLElement.prototype, 'scrollHeight', originalScrollHeight)
})

describe('DebugLogList', () => {
  it('renders parsed time, level and text columns with error and warn states', async () => {
    const logs = [
      makeLog('12:41:02.114 INFO ready'),
      makeLog('12:41:03.004 WARN slow'),
      makeLog('12:41:04.000 ERROR failed'),
    ]
    const wrapper = mountList({ logs })
    await nextTick()

    const rows = wrapper.findAll('.debug-log-list__line')
    expect(rows).toHaveLength(3)
    expect(wrapper.get('.debug-log-list__scroll').attributes('role')).toBe('log')
    expect(wrapper.get('.debug-log-list__scroll').attributes('tabindex')).toBe('0')
    expect(wrapper.get('.debug-log-list__time').text()).toBe('12:41:02.114')
    expect(wrapper.get('.debug-log-list__text').text()).toBe('ready')
    expect(wrapper.get('.debug-log-list__level--warn').text()).toBe('WARN')
    expect(wrapper.get('.debug-log-list__line--error').text()).toContain('failed')

    wrapper.unmount()
  })

  it('shows the empty state with title and text for missing, filtered and empty-session logs', () => {
    const noLogs = mountList()
    expect(noLogs.get('.debug-log-list__empty .empty-state__title').text()).toBe('Логов пока нет')
    expect(noLogs.get('.empty-state__text').text()).toBe('Строки появятся, когда лаунчер или игра что-нибудь запишут')
    expect(noLogs.find('.debug-log-list__scroll').exists()).toBe(false)
    noLogs.unmount()

    const filtered = mountList({ logs: [makeLog('12:00:00.000 INFO one')], filteredLogs: [] })
    expect(filtered.get('.debug-log-list__empty').text()).toBe('Под фильтр ничего не подошло')
    expect(filtered.find('.empty-state__text').exists()).toBe(false)
    filtered.unmount()

    const session = mountList({
      logs: [makeLog('12:00:00.000 INFO one')],
      activeLogs: [],
      filteredLogs: [],
      activeSession: 'Steve',
    })
    expect(session.get('.debug-log-list__empty').text()).toBe('В этой сессии пока нет логов')
    expect(session.find('.debug-log-list__scroll').exists()).toBe(false)
    session.unmount()
  })
})
