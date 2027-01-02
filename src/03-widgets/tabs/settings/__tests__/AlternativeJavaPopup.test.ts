import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { Button, Checkbox, Dropdown, type JavaDistribution } from '@/06-shared'

import AlternativeJavaPopup from '../AlternativeJavaPopup.vue'

const makeDistributions = (names: string[]): JavaDistribution[] =>
  names.map((name) => ({ name, apiParameter: `api-${name}` }))

const megabyte = 1024 * 1024

const mountPopup = (distributions: JavaDistribution[], overrides: Record<string, unknown> = {}) =>
  mount(AlternativeJavaPopup, {
    props: {
      visible: true,
      distributions,
      isDownloading: false,
      isDistributionsLoading: false,
      distributionsError: '',
      versionError: '',
      ...overrides,
    },
    attachTo: document.body,
  })

describe('AlternativeJavaPopup', () => {
  afterEach((): void => {
    document.body.innerHTML = ''
  })

  it('maps distributions to dropdown options and follows prop updates', async () => {
    const wrapper = mountPopup(makeDistributions(['Adoptium', 'Azul']))

    const options = (): unknown => wrapper.getComponent(Dropdown).props('options')
    expect(options()).toEqual([
      { title: 'Adoptium', value: 'Adoptium' },
      { title: 'Azul', value: 'Azul' },
    ])

    await wrapper.setProps({ distributions: makeDistributions(['BellSoft']) })
    expect(options()).toEqual([{ title: 'BellSoft', value: 'BellSoft' }])

    wrapper.unmount()
  })

  it('shows the progress bar with percentages while downloading a known total', async () => {
    const wrapper = mountPopup([], {
      isDownloading: true,
      downloaded: 2.5 * megabyte,
      total: 10 * megabyte,
    })
    await wrapper.vm.$nextTick()

    const bar = document.body.querySelector('.progress-bar')
    expect(bar).not.toBeNull()
    expect(bar?.querySelector('.progress-bar__fill')).not.toBeNull()
    expect(bar?.textContent).toContain('25%')
    expect(bar?.getAttribute('aria-label')).toBe('Прогресс загрузки Java')
    expect(document.body.querySelector('.preloader')).toBeNull()
    expect(document.body.textContent).toMatch(/Скачано: 2\.5 МБ/)

    wrapper.unmount()
  })

  it('shows the progress bar and downloaded bytes label when the total is unknown', async () => {
    const wrapper = mountPopup([], {
      isDownloading: true,
      downloaded: 1.5 * megabyte,
      total: 0,
    })
    await wrapper.vm.$nextTick()

    const bar = document.body.querySelector('.progress-bar')
    expect(bar).not.toBeNull()
    expect(bar?.getAttribute('aria-valuenow')).toBe('0')
    expect(document.body.querySelector('.preloader')).toBeNull()
    expect(document.body.querySelector('.alt-java-popup__downloaded')?.textContent).toBe('Скачано: 1.5 МБ')

    wrapper.unmount()
  })

  it('keeps the full progress bar and shows the unpacking phase while extracting', async () => {
    const wrapper = mountPopup([], {
      isDownloading: true,
      downloaded: 10 * megabyte,
      total: 10 * megabyte,
      phase: 'extract',
    })
    await wrapper.vm.$nextTick()

    const bar = document.body.querySelector('.progress-bar')
    expect(bar?.getAttribute('aria-valuenow')).toBe('100')
    expect(document.body.querySelector('.progress-bar__label')).toBeNull()
    expect(document.body.querySelector('.alt-java-popup__phase')?.textContent).toContain('Распаковка')
    expect(document.body.querySelector('.alt-java-popup__extract-hint')?.textContent).toContain('Извлечение файлов')
    expect(document.body.querySelector('.preloader')).toBeNull()
    expect(document.body.querySelector('.alt-java-popup__downloaded')).toBeNull()

    wrapper.unmount()
  })

  it('emits cancel from the cancel button while downloading', async () => {
    const wrapper = mountPopup([], { isDownloading: true })
    await wrapper.vm.$nextTick()

    document.body.querySelector<HTMLElement>('.alt-java-popup__btn')?.click()

    expect(wrapper.emitted('cancel')).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-14: форма показывает вендоров, подсказку про авто-версию, флажок замены и обе кнопки', () => {
    const wrapper = mountPopup(makeDistributions(['Adoptium', 'Azul']))

    const panel = document.body.querySelector('.alt-java-popup')
    expect(panel).not.toBeNull()
    expect(wrapper.findComponent(Dropdown).exists()).toBe(true)
    expect(wrapper.findComponent(Dropdown).props('label')).toBe('Вендор')
    expect(document.body.querySelector('.input__label')?.textContent).toBe('Версия Java')
    expect(document.body.querySelector('input')?.getAttribute('placeholder')).toContain('Авто')
    expect(wrapper.findComponent(Checkbox).props('label')).toBe('Заменить Java по умолчанию')

    const buttons = wrapper.findAllComponents(Button).map((button) => button.text())
    expect(buttons).toContain('Загрузить')
    expect(buttons).toContain('Отмена')

    wrapper.unmount()
  })

  it('TC-14: ошибка списка вендоров показывается плашкой с повтором и блокирует загрузку', async () => {
    const wrapper = mountPopup([], { distributionsError: 'Список вендоров недоступен' })
    await wrapper.vm.$nextTick()

    const alert = document.body.querySelector('[role="alert"]')
    expect(alert).not.toBeNull()
    expect(alert?.textContent).toContain('Список вендоров недоступен')

    const retry = wrapper.findAllComponents(Button).find((button) => button.text().includes('Повторить'))
    expect(retry).toBeDefined()
    await retry?.trigger('click')
    expect(wrapper.emitted('retry')).toHaveLength(1)

    const download = wrapper.findAllComponents(Button).find((button) => button.text() === 'Загрузить')
    expect(download?.props('isDisabled')).toBe(true)

    wrapper.unmount()
  })

  it('TC-15: во время скачивания видны полоса, проценты и размер скачанного, Отмена доступна', async () => {
    const wrapper = mountPopup([], {
      isDownloading: true,
      downloaded: 2.5 * megabyte,
      total: 10 * megabyte,
    })
    await wrapper.vm.$nextTick()

    const panel = document.body.querySelector('.alt-java-popup')
    expect(panel?.querySelector('.progress-bar')).not.toBeNull()
    expect(panel?.textContent).toContain('25%')
    expect(panel?.textContent).toMatch(/Скачано: 2\.5 МБ/)

    const cancel = wrapper.findAllComponents(Button).find((button) => button.text() === 'Отмена')
    expect(cancel?.props('isDisabled')).toBeFalsy()
    await cancel?.trigger('click')
    expect(wrapper.emitted('cancel')).toHaveLength(1)

    wrapper.unmount()
  })

  it('TC-15: во время распаковки полоса заполнена, видны фаза и Отмена, проценты скрыты', async () => {
    const wrapper = mountPopup([], {
      isDownloading: true,
      downloaded: 10 * megabyte,
      total: 10 * megabyte,
      phase: 'extract',
    })
    await wrapper.vm.$nextTick()

    const panel = document.body.querySelector('.alt-java-popup')
    expect(panel?.textContent).toContain('Распаковка')
    expect(panel?.querySelector('.progress-bar')?.getAttribute('aria-valuenow')).toBe('100')
    expect(panel?.querySelector('.progress-bar__label')).toBeNull()
    expect(panel?.textContent).not.toContain('%')
    expect(wrapper.findAllComponents(Button).some((button) => button.text() === 'Отмена')).toBe(true)

    wrapper.unmount()
  })

  it('TC-16: Загрузить запускает скачивание, Отмена закрывает окно', async () => {
    const wrapper = mountPopup(makeDistributions(['Adoptium']), { selectedDistribution: 'Adoptium' })

    const download = wrapper.findAllComponents(Button).find((button) => button.text() === 'Загрузить')
    expect(download?.props('isDisabled')).toBeFalsy()
    await download?.trigger('click')
    expect(wrapper.emitted('download')).toHaveLength(1)

    const cancel = wrapper.findAllComponents(Button).find((button) => button.text() === 'Отмена')
    await cancel?.trigger('click')
    expect(wrapper.emitted('close')).toHaveLength(1)

    wrapper.unmount()
  })
})
