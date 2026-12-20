import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import LauncherUpdate from '../LauncherUpdate.vue'
import { applyUpdateCmd, getLauncherVersions } from '@/06-shared/api'
import { useCoreStore, useNotificationStore } from '@/05-entities'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  applyUpdateCmd: vi.fn(),
  getLauncherVersions: vi.fn(),
}))

const VERSIONS_ERROR = 'Не удалось загрузить список версий лаунчера'

const mountUpdate = async (): Promise<VueWrapper> => {
  const wrapper = mount(LauncherUpdate)
  await flushPromises()
  return wrapper
}

const applyButton = (wrapper: VueWrapper): DOMWrapper<Element> => {
  const button = wrapper.findAll('button').find((item) => item.text() === 'Установить')
  if (!button) throw new Error('Кнопка «Установить» не найдена')
  return button
}

const openList = async (wrapper: VueWrapper): Promise<void> => {
  await wrapper.get('[role="combobox"]').trigger('click')
}

const versionOptions = (wrapper: VueWrapper): DOMWrapper<Element>[] =>
  wrapper.findAll('[role="option"]')

const selectVersion = async (wrapper: VueWrapper, version: string): Promise<void> => {
  if (versionOptions(wrapper).length === 0) await openList(wrapper)
  const option = versionOptions(wrapper).find((item) => item.text().includes(version))
  if (!option) throw new Error(`Версия ${version} не найдена в списке`)
  await option.trigger('click')
}

describe('LauncherUpdate', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
    useCoreStore().version = '1.2.3'
    vi.mocked(getLauncherVersions).mockReset()
    vi.mocked(getLauncherVersions).mockResolvedValue([
      { version: '1.3.0' },
      { version: '1.2.3' },
    ])
    vi.mocked(applyUpdateCmd).mockReset()
    vi.mocked(applyUpdateCmd).mockResolvedValue(undefined)
  })

  it('shows the launcher version row with the installed and available versions', async () => {
    const wrapper = await mountUpdate()

    expect(wrapper.get('.settings-row__label').text()).toBe('Версия лаунчера')
    expect(wrapper.get('.settings-row__hint').text()).toBe('Установлена v1.2.3, доступна v1.3.0')
    expect(applyButton(wrapper).attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('takes the available version from the head of the newest-first server list', async () => {
    vi.mocked(getLauncherVersions).mockResolvedValue([
      { version: '1.4.0' },
      { version: '1.3.0' },
      { version: '1.2.3' },
    ])
    const wrapper = await mountUpdate()

    expect(wrapper.get('.settings-row__hint').text()).toBe('Установлена v1.2.3, доступна v1.4.0')

    wrapper.unmount()
  })

  it('shows only the installed version when the newest release is already running', async () => {
    vi.mocked(getLauncherVersions).mockResolvedValue([
      { version: '1.2.3' },
      { version: '1.2.2' },
    ])
    const wrapper = await mountUpdate()

    expect(wrapper.get('.settings-row__hint').text()).toBe('Установлена v1.2.3')
    expect(wrapper.get('.settings-row__hint').text()).not.toContain('доступна')

    wrapper.unmount()
  })

  it('names the version list by the row label and keeps its 190px width', async () => {
    const wrapper = await mountUpdate()

    const label = wrapper.get('.settings-row__label')
    const trigger = wrapper.get('[role="combobox"]')
    const select = wrapper.get('.select-base')

    expect(trigger.attributes('aria-labelledby')).toBe(label.attributes('id'))
    expect(select.attributes('style')).toContain('width: var(--launcher-update-select-width)')

    wrapper.unmount()
  })

  it('loads the version list and enables the apply only for another version', async () => {
    const wrapper = await mountUpdate()

    await openList(wrapper)
    expect(versionOptions(wrapper)).toHaveLength(2)
    expect(versionOptions(wrapper).map((item) => item.text()).join(' ')).toContain('1.2.3')
    expect(versionOptions(wrapper).map((item) => item.text()).join(' ')).toContain('1.3.0')

    await selectVersion(wrapper, '1.3.0')

    expect(applyButton(wrapper).attributes('disabled')).toBeUndefined()

    wrapper.unmount()
  })

  it('keeps the apply disabled while no version is selected', async () => {
    vi.mocked(getLauncherVersions).mockResolvedValue([])
    const wrapper = await mountUpdate()

    expect(applyButton(wrapper).attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('shows the empty state instead of the dropdown when the version list is empty', async () => {
    vi.mocked(getLauncherVersions).mockResolvedValue([])
    const wrapper = await mountUpdate()

    expect(wrapper.find('[role="combobox"]').exists()).toBe(false)
    expect(wrapper.get('.launcher-update__empty').text()).toBe('Доступные версии лаунчера не найдены')
    expect(applyButton(wrapper).attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('shows the list error in the card and reloads the list on retry', async () => {
    vi.mocked(getLauncherVersions).mockRejectedValueOnce(new Error(VERSIONS_ERROR))
    const wrapper = await mountUpdate()

    const error = wrapper.get('.load-error-row')
    expect(error.text()).toContain(VERSIONS_ERROR)
    expect(wrapper.find('.launcher-update__empty').exists()).toBe(false)
    const retry = error.findAll('button').find((item) => item.text() === 'Повторить')
    expect(retry).toBeDefined()
    if (!retry) return

    vi.mocked(getLauncherVersions).mockResolvedValueOnce([{ version: '1.3.0' }])
    await retry.trigger('click')
    await flushPromises()

    expect(getLauncherVersions).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.load-error-row').exists()).toBe(false)

    wrapper.unmount()
  })

  it('applies the selected version only after the restart confirmation', async () => {
    const wrapper = await mountUpdate()
    const notification = useNotificationStore()

    await selectVersion(wrapper, '1.3.0')
    await applyButton(wrapper).trigger('click')

    expect(notification.popupVisible).toBe(true)
    expect(notification.popupMessage).toContain('перезапустится')

    notification.resolvePopup(false)
    await flushPromises()

    expect(applyUpdateCmd).not.toHaveBeenCalled()

    await applyButton(wrapper).trigger('click')
    expect(notification.popupMessage).toContain('перезапустится')
    notification.resolvePopup(true)
    await flushPromises()

    expect(applyUpdateCmd).toHaveBeenCalledWith('1.3.0')
    expect(notification.message).toContain('1.3.0')

    wrapper.unmount()
  })

  it('locks the list and the button while applying and does not apply twice', async () => {
    let releaseApply: () => void = () => {}
    vi.mocked(applyUpdateCmd).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          releaseApply = resolve
        }),
    )
    const wrapper = await mountUpdate()

    await selectVersion(wrapper, '1.3.0')
    await applyButton(wrapper).trigger('click')
    useNotificationStore().resolvePopup(true)
    await flushPromises()

    expect(applyButton(wrapper).classes()).toContain('loading')
    expect(applyButton(wrapper).attributes('disabled')).toBeDefined()
    expect(wrapper.get('.select-base').classes()).toContain('select-base--disabled')

    await applyButton(wrapper).trigger('click')
    expect(applyUpdateCmd).toHaveBeenCalledTimes(1)

    releaseApply()
    await flushPromises()

    expect(applyUpdateCmd).toHaveBeenCalledTimes(1)

    wrapper.unmount()
  })
})
