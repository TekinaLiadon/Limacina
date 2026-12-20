import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import SetupPathStep from '../SetupPathStep.vue'
import { initializeLauncher, saveAnimationsEnabled } from '@/06-shared/api'
import { useOfflineSetup } from '@/04-features'
import { useCoreStore, useNotificationStore } from '@/05-entities'
import type { LauncherConfig } from '@/06-shared'
import { stubMatchMedia } from '@/test-support/dom'
import { makeLauncherConfig } from '@/test-support/fixtures'
import { withSetup } from '@/test-support/withSetup'

const api = vi.hoisted(() => ({
  initializeLauncher: vi.fn(),
  saveAnimationsEnabled: vi.fn(),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  initializeLauncher: api.initializeLauncher,
  saveAnimationsEnabled: api.saveAnimationsEnabled,
}))

const shared = vi.hoisted(() => ({
  selectDirectory: vi.fn(),
}))

vi.mock('@/06-shared', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared')>()),
  selectDirectory: shared.selectDirectory,
}))

const router = vi.hoisted(() => ({
  push: vi.fn(),
  replace: vi.fn(),
  currentRoute: { name: 'Setup' },
}))

vi.mock('vue-router', () => ({
  useRouter: (): { push: typeof router.push; replace: typeof router.replace } => router,
  useRoute: (): { name: string } => router.currentRoute,
}))

const normalize = (text: string): string => text.replace(/\s+/g, ' ').trim()

const leafByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> | undefined =>
  wrapper.findAll('*').find((item) =>
    item.element.children.length === 0
    && normalize(item.text()) === text
    && item.element.tagName !== 'SCRIPT'
    && item.element.tagName !== 'STYLE')

const buttonByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const match = wrapper.findAll('button').find((button) => normalize(button.text()) === text)
  if (!match) throw new Error(`Кнопка «${text}» не найдена`)
  return match
}

let pinia: Pinia

const mountStep = (): VueWrapper => mount(SetupPathStep, { global: { plugins: [pinia] } })

const inputValue = (wrapper: VueWrapper): string =>
  (wrapper.get('input').element as HTMLInputElement).value

beforeEach((): void => {
  pinia = createPinia()
  setActivePinia(pinia)
  vi.spyOn(console, 'error').mockImplementation(() => {})
  stubMatchMedia()
  vi.mocked(initializeLauncher).mockReset()
  vi.mocked(saveAnimationsEnabled).mockReset()
  vi.mocked(saveAnimationsEnabled).mockResolvedValue(makeLauncherConfig({ launcherPath: '/games/Limacina' }))
  shared.selectDirectory.mockReset()
  router.push.mockReset()
  router.replace.mockReset()
  router.currentRoute.name = 'Setup'
  const core = useCoreStore()
  core.offlineBuild = true
  core.defaultParentPath = '/games'
  core.launcherName = 'Limacina'
})

afterEach((): void => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('SetupPathStep', () => {
  it('keeps the first-run head of the step card', () => {
    const wrapper = mountStep()

    expect(leafByText(wrapper, 'Первый запуск')).toBeDefined()
    expect(normalize(wrapper.get('h1').text())).toBe('Настройка лаунчера')
    expect(leafByText(wrapper, 'Укажите папку для хранения файлов лаунчера')).toBeDefined()

    wrapper.unmount()
  })

  it('TC-3: seeds the path from defaultParentPath and disables Save while the path is empty', () => {
    const wrapper = mountStep()

    expect(inputValue(wrapper)).toBe('/games')
    expect(buttonByText(wrapper, 'Сохранить').attributes('disabled')).toBeUndefined()
    wrapper.unmount()

    useCoreStore().defaultParentPath = ''
    const emptyWrapper = mountStep()

    expect(inputValue(emptyWrapper)).toBe('')
    expect(buttonByText(emptyWrapper, 'Сохранить').attributes('disabled')).toBeDefined()
    emptyWrapper.unmount()
  })

  it('TC-4: opens the folder dialog and shows the picked folder in the path field and install path panel', async () => {
    shared.selectDirectory.mockResolvedValue('/other/games')
    const wrapper = mountStep()

    await buttonByText(wrapper, 'Обзор').trigger('click')
    await flushPromises()

    expect(shared.selectDirectory).toHaveBeenCalledTimes(1)
    expect(inputValue(wrapper)).toBe('/other/games')
    expect(leafByText(wrapper, 'Путь установки')).toBeDefined()
    expect(normalize(wrapper.text())).toContain('/other/games/Limacina')

    wrapper.unmount()
  })

  it('TC-5: keeps the previous path and shows no error when the folder dialog is cancelled', async () => {
    shared.selectDirectory.mockResolvedValue(null)
    const wrapper = mountStep()

    await buttonByText(wrapper, 'Обзор').trigger('click')
    await flushPromises()

    expect(inputValue(wrapper)).toBe('/games')
    expect(normalize(wrapper.text())).toContain('/games/Limacina')
    const liveTexts = wrapper
      .findAll('[role="status"], [role="alert"], [aria-live]')
      .map((item) => normalize(item.text()))
      .filter((text) => text !== '')
    expect(liveTexts).toEqual([])

    wrapper.unmount()
  })

  it('TC-6: shows the folder dialog error next to the path field and keeps the previous path', async () => {
    shared.selectDirectory.mockRejectedValue(new Error('Диалог выбора папки недоступен'))
    const wrapper = mountStep()

    await buttonByText(wrapper, 'Обзор').trigger('click')
    await flushPromises()
    await nextTick()

    expect(inputValue(wrapper)).toBe('/games')
    const live = wrapper.findAll('[role="status"], [role="alert"], [aria-live]')
    const error = live.find((item) => normalize(item.text()).includes('Диалог выбора папки недоступен'))
    expect(error).toBeDefined()

    const elements = Array.from(wrapper.element.querySelectorAll('*'))
    const inputElement = wrapper.get('input').element
    const errorIndex = elements.indexOf(error!.element)
    const inputIndex = elements.indexOf(inputElement)
    expect(errorIndex).toBeGreaterThan(inputIndex)
    const panelLabel = wrapper.findAll('*').find((item) =>
      item.element.children.length === 0
      && normalize(item.text()) === 'Путь установки'
      && item.element.tagName !== 'LABEL')
    if (panelLabel) {
      expect(errorIndex).toBeLessThan(elements.indexOf(panelLabel.element))
    }

    wrapper.unmount()
  })

  it('TC-7: disables Save with aria-busy while loading and ignores a second click', async () => {
    let resolveInit: (config: LauncherConfig) => void = () => {}
    vi.mocked(initializeLauncher).mockImplementationOnce(
      () => new Promise<LauncherConfig>((resolve) => {
        resolveInit = resolve
      }),
    )
    const wrapper = mountStep()
    const save = buttonByText(wrapper, 'Сохранить')

    await save.trigger('click')
    await nextTick()
    expect(initializeLauncher).toHaveBeenCalledTimes(1)
    expect(save.attributes('disabled')).toBeDefined()
    expect(save.attributes('aria-busy')).toBe('true')

    await save.trigger('click')
    expect(initializeLauncher).toHaveBeenCalledTimes(1)

    resolveInit(makeLauncherConfig({ launcherPath: '/games/Limacina' }))
    await flushPromises()
    expect(initializeLauncher).toHaveBeenCalledTimes(1)

    wrapper.unmount()
  })

  it('TC-8: shows the initialize error as a notification, keeps the path and stays on the step', async () => {
    vi.mocked(initializeLauncher).mockRejectedValue(new Error('disk error'))
    const wrapper = mountStep()
    const setup = withSetup(() => useOfflineSetup())
    const core = useCoreStore()
    const notification = useNotificationStore()

    expect(setup.result.step.value).toBe(1)
    await buttonByText(wrapper, 'Сохранить').trigger('click')
    await flushPromises()
    await nextTick()

    expect(notification.message).toBe('disk error')
    expect(notification.visible).toBe(true)
    expect(inputValue(wrapper)).toBe('/games')
    expect(setup.result.step.value).toBe(1)
    expect(core.hasLauncherConfig).toBe(false)

    notification.hide()
    setup.unmount()
    wrapper.unmount()
  })
})
