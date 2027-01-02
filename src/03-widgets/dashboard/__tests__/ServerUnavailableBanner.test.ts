import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { useCoreStore, useServerStore } from '@/05-entities'
import { makeProjectConfig } from '@/test-support/fixtures'
import { seedProjectConfig } from '@/test-support/projectScope'
import ServerUnavailableBanner from '../ServerUnavailableBanner.vue'

const mountBanner = (online: boolean, reachable: boolean | null) => {
  const pinia = createPinia()
  setActivePinia(pinia)
  seedProjectConfig(useCoreStore(), makeProjectConfig({ projectName: 'proj', online }))
  useServerStore().setReachable('proj', reachable)
  return mount(ServerUnavailableBanner, { global: { plugins: [pinia] } })
}

describe('ServerUnavailableBanner', () => {
  it('shows the error notice when the current online project server is unreachable', () => {
    const wrapper = mountBanner(true, false)
    const banner = wrapper.find('.server-unavailable-banner')

    expect(banner.exists()).toBe(true)
    expect(banner.attributes('role')).toBe('alert')
    expect(banner.text()).toContain('Сервер лаунчера недоступен')

    wrapper.unmount()
  })

  it('stays hidden while the server is reachable, unknown or the project is offline', () => {
    for (const [online, reachable] of [[true, true], [true, null], [false, false]] as const) {
      const wrapper = mountBanner(online, reachable)

      expect(wrapper.find('.server-unavailable-banner').exists()).toBe(false)

      wrapper.unmount()
    }
  })

  it('builds on the shared error notice mixin', () => {
    const source = readFileSync(join(process.cwd(), 'src/03-widgets/dashboard/ServerUnavailableBanner.vue'), 'utf-8')

    expect(source).toContain('@include mixins.notice(error)')
    expect(source).not.toContain('--delete-bg')
    expect(source).not.toContain('--delete-text')
  })
})
