import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import AddProfileTab from '@/03-widgets/tabs/AddProfileTab.vue'
import {
  clearSession,
  createOfflineProfile,
  createServerProfile,
  getLoaderVersions,
  getMinecraftVersions,
} from '@/06-shared/api'
import { useLaunchStore, useNotificationStore } from '@/05-entities'

const push = vi.hoisted(() => vi.fn())

vi.mock('vue-router', () => ({
  useRouter: (): { push: typeof push } => ({ push }),
}))

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  clearSession: vi.fn(),
  createOfflineProfile: vi.fn(),
  createServerProfile: vi.fn(),
  getLoaderVersions: vi.fn(),
  getMinecraftVersions: vi.fn(),
}))

const normalize = (text: string): string => text.replace(/\s+/g, ' ').trim()

const mountPage = () => mount(AddProfileTab, { props: { embedded: false } })

const labelByText = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const label = wrapper
    .findAll('label, span')
    .find((item) =>
      item.element.children.length === 0
      && normalize(item.text()) === text)
  if (!label) throw new Error(`Подпись «${text}» не найдена`)
  return label
}

const inputByLabel = (wrapper: VueWrapper, labelText: string): DOMWrapper<HTMLInputElement> => {
  const label = labelByText(wrapper, labelText)
  const id = label.attributes('for')
  if (!id) throw new Error(`Подпись «${labelText}» не связана с полем через for`)
  const input = wrapper.findAll<HTMLInputElement>('input').find((item) => item.attributes('id') === id)
  if (!input) throw new Error(`Поле для подписи «${labelText}» не найдено`)
  return input
}

const fieldByLabel = (wrapper: VueWrapper, labelText: string): DOMWrapper<Element> => {
  const label = labelByText(wrapper, labelText)
  const dropdown = label.element.closest('.dropdown')
  if (dropdown !== null) return new DOMWrapper(dropdown)
  let node: Element | null = label.element.parentElement
  while (node !== null && node.querySelector('[role="combobox"]') === null) {
    node = node.parentElement
  }
  if (node === null) throw new Error(`Поле «${labelText}» не найдено`)
  return new DOMWrapper(node)
}

const chooseOption = async (wrapper: VueWrapper, fieldLabel: string, optionTitle: string): Promise<void> => {
  const field = fieldByLabel(wrapper, fieldLabel)
  const trigger = field.find('.select-base__value')
  if (!trigger.exists()) throw new Error(`Список «${fieldLabel}» не найден`)
  await trigger.trigger('click')
  await nextTick()
  const option = wrapper
    .findAll('.select-base-options__item')
    .find((item) => normalize(item.text()) === optionTitle)
  if (!option) throw new Error(`Вариант «${optionTitle}» в списке «${fieldLabel}» не найден`)
  await option.trigger('click')
  await flushPromises()
}

const checkboxByLabel = (wrapper: VueWrapper, text: string): DOMWrapper<HTMLInputElement> => {
  const label = wrapper
    .findAll('label')
    .find((item) => normalize(item.text()).includes(text))
  const input = label?.find<HTMLInputElement>('input[type="checkbox"]')
  if (!input) throw new Error(`Флажок «${text}» не найден`)
  return input
}

const buttonByText = (wrapper: VueWrapper, text: string): DOMWrapper<HTMLButtonElement> => {
  const button = wrapper
    .findAll<HTMLButtonElement>('button')
    .find((item) => normalize(item.text()) === text)
  if (!button) throw new Error(`Кнопка «${text}» не найдена`)
  return button
}

const requireTextLeaf = (wrapper: VueWrapper, text: string): DOMWrapper<Element> => {
  const leaf = wrapper
    .findAll('*')
    .find((item) =>
      item.element.children.length === 0
      && normalize(item.text()) === text
      && item.element.tagName !== 'BUTTON')
  if (!leaf) throw new Error(`Текст «${text}» не найден`)
  return leaf
}

const isDescribedBy = (control: DOMWrapper<Element>, error: DOMWrapper<Element>): boolean =>
  control.attributes('aria-describedby') !== undefined
  && control.attributes('aria-describedby') === error.attributes('id')

const openOffline = async (wrapper: VueWrapper): Promise<void> => {
  const tab = wrapper
    .findAll('[role="tab"]')
    .find((item) => normalize(item.text()) === 'Одиночная игра')
  if (!tab) throw new Error('Сегмент «Одиночная игра» не найден')
  await tab.trigger('click')
  await flushPromises()
}

describe('add-profile forms', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.spyOn(console, 'error').mockImplementation(() => {})
    push.mockReset()
    vi.mocked(clearSession).mockReset().mockResolvedValue(undefined)
    vi.mocked(createOfflineProfile).mockReset()
    vi.mocked(createServerProfile).mockReset()
    vi.mocked(getLoaderVersions).mockReset().mockResolvedValue([])
    vi.mocked(getMinecraftVersions).mockReset().mockResolvedValue(['1.20.1'])
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('TC-7: shows the loader version field only for loaders other than Vanilla', async () => {
    vi.mocked(getLoaderVersions).mockResolvedValue(['0.16.9'])
    const wrapper = mountPage()
    await openOffline(wrapper)

    const hasLoaderVersionLabel = (): boolean =>
      wrapper.findAll('label, span').some((item) => normalize(item.text()) === 'Версия загрузчика')

    expect(hasLoaderVersionLabel()).toBe(false)
    await chooseOption(wrapper, 'Загрузчик модов', 'Fabric')
    expect(hasLoaderVersionLabel()).toBe(true)
    await chooseOption(wrapper, 'Загрузчик модов', 'Forge')
    expect(hasLoaderVersionLabel()).toBe(true)
    await chooseOption(wrapper, 'Загрузчик модов', 'NeoForge')
    expect(hasLoaderVersionLabel()).toBe(true)
    await chooseOption(wrapper, 'Загрузчик модов', 'Без загрузчика (Vanilla)')
    expect(hasLoaderVersionLabel()).toBe(false)
    expect(getLoaderVersions).toHaveBeenCalledWith('fabric', '1.20.1')
    expect(getLoaderVersions).toHaveBeenCalledWith('forge', '1.20.1')
    expect(getLoaderVersions).toHaveBeenCalledWith('neoforge', '1.20.1')

    wrapper.unmount()
  })

  it('TC-8: refetches the Minecraft versions when the snapshots checkbox toggles', async () => {
    const snapshotVersions = ['1.21.4', '1.21.3', '1.21.2', '1.21.1', '1.20.6', '1.20.4', '1.20.1']
    vi.mocked(getMinecraftVersions)
      .mockResolvedValueOnce(['1.20.1'])
      .mockResolvedValueOnce(snapshotVersions)
    const wrapper = mountPage()
    await openOffline(wrapper)

    expect(getMinecraftVersions).toHaveBeenCalledTimes(1)
    expect(getMinecraftVersions).toHaveBeenLastCalledWith(false)
    await checkboxByLabel(wrapper, 'Показывать снапшоты').setValue(true)
    await flushPromises()
    expect(getMinecraftVersions).toHaveBeenCalledTimes(2)
    expect(getMinecraftVersions).toHaveBeenLastCalledWith(true)

    const versionField = fieldByLabel(wrapper, 'Версия Minecraft')
    const trigger = versionField.find('.select-base__value')
    await trigger.trigger('click')
    await nextTick()
    expect(wrapper.findAll('.select-base-options__item').map((item) => normalize(item.text()))).toEqual(snapshotVersions)
    await trigger.trigger('keydown', { key: 'Escape' })
    await nextTick()

    await checkboxByLabel(wrapper, 'Показывать снапшоты').setValue(false)
    await flushPromises()
    expect(getMinecraftVersions).toHaveBeenCalledTimes(3)
    expect(getMinecraftVersions).toHaveBeenLastCalledWith(false)

    wrapper.unmount()
  })

  it('TC-9: shows the Minecraft versions error next to the version field, keeps the list empty and disables Create profile', async () => {
    vi.mocked(getMinecraftVersions).mockRejectedValue(new Error('manifest unreachable'))
    const wrapper = mountPage()
    await openOffline(wrapper)

    const error = requireTextLeaf(wrapper, 'manifest unreachable')
    const field = fieldByLabel(wrapper, 'Версия Minecraft')
    const control = field.find('[role="combobox"]')
    expect(field.element.contains(error.element)).toBe(true)
    expect(control.element.compareDocumentPosition(error.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(isDescribedBy(control, error)).toBe(true)
    expect(control.attributes('aria-disabled')).toBe('true')
    await control.trigger('click')
    await nextTick()
    expect(wrapper.find('.select-base-options').exists()).toBe(false)
    expect(buttonByText(wrapper, 'Создать профиль').attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('TC-10: shows the loader versions error next to the loader version field and clears the selected loader version', async () => {
    vi.mocked(getLoaderVersions)
      .mockResolvedValueOnce(['0.16.9'])
      .mockRejectedValueOnce(new Error('loader unreachable'))
    const wrapper = mountPage()
    await openOffline(wrapper)

    await chooseOption(wrapper, 'Загрузчик модов', 'Fabric')
    const selectedField = fieldByLabel(wrapper, 'Версия загрузчика')
    expect(normalize(selectedField.find('.select-base__title').text())).toBe('0.16.9')

    await chooseOption(wrapper, 'Загрузчик модов', 'Forge')
    expect(getLoaderVersions).toHaveBeenLastCalledWith('forge', '1.20.1')
    const error = requireTextLeaf(wrapper, 'loader unreachable')
    const field = fieldByLabel(wrapper, 'Версия загрузчика')
    const control = field.find('[role="combobox"]')
    expect(field.element.contains(error.element)).toBe(true)
    expect(control.element.compareDocumentPosition(error.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(isDescribedBy(control, error)).toBe(true)
    expect(normalize(field.find('.select-base__title').text())).not.toBe('0.16.9')
    expect(normalize(field.find('.select-base__title').text())).toBe('')

    wrapper.unmount()
  })

  it('TC-11: reports missing loader versions and keeps the entered form values', async () => {
    vi.mocked(getLoaderVersions).mockResolvedValue([])
    const wrapper = mountPage()
    await openOffline(wrapper)

    await inputByLabel(wrapper, 'Название профиля').setValue('My profile')
    await chooseOption(wrapper, 'Загрузчик модов', 'NeoForge')
    const message = 'Нет версий neoforge для Minecraft 1.20.1'
    const error = requireTextLeaf(wrapper, message)
    const field = fieldByLabel(wrapper, 'Версия загрузчика')
    expect(field.element.contains(error.element)).toBe(true)
    expect(isDescribedBy(field.find('[role="combobox"]'), error)).toBe(true)
    expect(inputByLabel(wrapper, 'Название профиля').element.value).toBe('My profile')
    expect(normalize(fieldByLabel(wrapper, 'Версия Minecraft').find('.select-base__title').text())).toBe('1.20.1')
    expect(normalize(fieldByLabel(wrapper, 'Загрузчик модов').find('.select-base__title').text())).toBe('NeoForge')

    wrapper.unmount()
  })

  it('TC-14: blocks adding a profile while a game is running or launching and notifies the reason', async () => {
    const launch = useLaunchStore()
    const wrapper = mountPage()

    launch.gameUsernames = ['Steve']
    await inputByLabel(wrapper, 'Адрес сервера').setValue('mc.example.com')
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(createServerProfile).not.toHaveBeenCalled()
    expect(push).not.toHaveBeenCalled()
    expect(useNotificationStore().message).toBe('Нельзя добавить профиль, пока запущена игра')

    launch.gameUsernames = []
    launch.isLaunching = true
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(createServerProfile).not.toHaveBeenCalled()
    expect(useNotificationStore().message).toBe('Дождитесь завершения запуска игры')

    await openOffline(wrapper)
    await inputByLabel(wrapper, 'Название профиля').setValue('My profile')
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(createOfflineProfile).not.toHaveBeenCalled()
    expect(useNotificationStore().message).toBe('Дождитесь завершения запуска игры')

    wrapper.unmount()
  })
})
