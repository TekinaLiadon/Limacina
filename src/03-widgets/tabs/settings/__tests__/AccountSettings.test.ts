import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type DOMWrapper, type VueWrapper } from '@vue/test-utils'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import AccountSettings from '../AccountSettings.vue'
import { changePassword, getSessionInfo } from '@/06-shared/api'
import {
  MIN_PASSWORD_LENGTH,
  useAccountsStore,
  useCoreStore,
  useNotificationStore,
} from '@/05-entities'
import type { SessionInfo } from '@/06-shared'
import { makeProjectConfig } from '@/test-support/fixtures'
import { setProjectScope } from '@/test-support/projectScope'

vi.mock('@/06-shared/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/06-shared/api')>()),
  changePassword: vi.fn(),
  getSessionInfo: vi.fn(),
}))

const SESSION: SessionInfo = { uuid: 'u-1', username: 'alice' }
const SESSIONS_NOTICE = 'После смены пароля все сессии на других устройствах будут завершены'
const CURRENT_FIELD = 'Текущий пароль'
const NEW_FIELD = 'Новый пароль'
const CONFIRM_FIELD = 'Повторите новый пароль'
const FIELD_NAMES = [CURRENT_FIELD, NEW_FIELD, CONFIRM_FIELD]

let page: VueWrapper | undefined

const setupStores = (options: { online?: boolean; session?: SessionInfo | null } = {}): void => {
  const { online = true, session = SESSION } = options
  const core = useCoreStore()
  setProjectScope(core, 'proj')
  core.setProjectConfig(makeProjectConfig({ online }))
  useAccountsStore().session = session
}

const mountPage = async (): Promise<VueWrapper> => {
  page = mount(AccountSettings)
  await flushPromises()
  return page
}

const normalizedText = (text: string): string => text.replace(/\s+/g, ' ').trim()

const cardTitles = (wrapper: VueWrapper): string[] =>
  wrapper.findAll('.settings-section__title').map((node) => normalizedText(node.text()))

const cardByTitle = (wrapper: VueWrapper, title: string): DOMWrapper<Element> => {
  const card = wrapper
    .findAll('.settings-section')
    .find((node) => normalizedText(node.get('.settings-section__title').text()) === title)
  if (!card) throw new Error(`Карточка «${title}» не найдена`)
  return card
}

const inputName = (input: HTMLInputElement): string => {
  const explicit = input.getAttribute('aria-label')
  if (explicit) return explicit
  const labelledBy = input.getAttribute('aria-labelledby')
  if (labelledBy) {
    const row = input.closest('.settings-row')
    const label = row?.querySelector('.settings-row__label')
    if (label) return normalizedText(label.textContent ?? '')
  }
  const labels = input.labels ? Array.from(input.labels) : []
  if (labels.length > 0) return normalizedText(labels.map((label) => label.textContent ?? '').join(' '))
  return normalizedText(input.closest('label')?.textContent ?? '')
}

const fieldByName = (wrapper: VueWrapper, name: string): DOMWrapper<HTMLInputElement> => {
  const field = wrapper.findAll<HTMLInputElement>('input').find((node) => inputName(node.element) === name)
  if (!field) throw new Error(`Поле «${name}» не найдено`)
  return field
}

const passwordFields = (wrapper: VueWrapper): DOMWrapper<HTMLInputElement>[] =>
  wrapper.findAll<HTMLInputElement>('input[type="password"]')

const submitButton = (wrapper: VueWrapper): DOMWrapper<HTMLButtonElement> => {
  const button = wrapper
    .findAll<HTMLButtonElement>('button')
    .find((node) => normalizedText(node.text()) === 'Сменить пароль')
  if (!button) throw new Error('Кнопка «Сменить пароль» не найдена')
  return button
}

const hasSubmitButton = (wrapper: VueWrapper): boolean =>
  wrapper.findAll('button').some((node) => normalizedText(node.text()) === 'Сменить пароль')

const isDisabled = (button: DOMWrapper<HTMLButtonElement>): boolean =>
  button.attributes('disabled') !== undefined

const fillForm = async (
  wrapper: VueWrapper,
  oldPassword = 'oldpassword',
  newPassword = 'newpassword',
  confirmPassword = newPassword,
): Promise<void> => {
  await fieldByName(wrapper, CURRENT_FIELD).setValue(oldPassword)
  await fieldByName(wrapper, NEW_FIELD).setValue(newPassword)
  await fieldByName(wrapper, CONFIRM_FIELD).setValue(confirmPassword)
}

const submitForm = async (wrapper: VueWrapper): Promise<void> => {
  await wrapper.get('form').trigger('submit')
  await flushPromises()
}

const describedElement = (wrapper: VueWrapper, field: DOMWrapper<HTMLInputElement>): DOMWrapper<Element> => {
  const id = field.attributes('aria-describedby')
  if (!id) throw new Error('У поля нет aria-describedby')
  const element = wrapper.find(`[id="${id}"]`)
  if (!element.exists()) throw new Error(`Элемент с id «${id}» не найден`)
  return element
}

beforeEach(() => {
  localStorage.clear()
  setActivePinia(createPinia())
  vi.spyOn(console, 'error').mockImplementation(() => {})
  vi.mocked(changePassword).mockReset().mockResolvedValue(undefined)
  vi.mocked(getSessionInfo).mockReset().mockResolvedValue(SESSION)
  setupStores()
})

afterEach(() => {
  page?.unmount()
  page = undefined
  vi.restoreAllMocks()
})

describe('AccountSettings', () => {
  it('opens as the Аккаунт page with the username subtitle and both cards in order', async () => {
    const wrapper = await mountPage()

    expect(wrapper.get('h2').text()).toBe('Аккаунт')
    const subtitle = normalizedText(wrapper.get('.settings-page-header__subtitle').text())
    expect(subtitle).toBe('alice')
    expect(cardTitles(wrapper)).toEqual(['Аккаунт', 'Смена пароля'])
  })

  it('shows the sessions notice under both cards as plain text', async () => {
    const wrapper = await mountPage()

    const notice = wrapper.findAll('*').filter((node) => normalizedText(node.text()) === SESSIONS_NOTICE).pop()
    if (!notice) throw new Error('Плашка о сессиях не найдена')

    const passwordCard = cardByTitle(wrapper, 'Смена пароля')
    expect(passwordCard.element.compareDocumentPosition(notice.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(notice.element.closest('.settings-section')).toBeNull()
    expect(notice.element.getAttribute('role')).not.toBe('alert')
  })

  it('fills the account card with the nickname field and its hint', async () => {
    const wrapper = await mountPage()
    const card = cardByTitle(wrapper, 'Аккаунт')
    const text = normalizedText(card.text())
    const nickname = wrapper.find('input')
    const nicknameRow = card.findAll('.settings-row').find((row) => normalizedText(row.text()).includes('Никнейм'))

    expect(text).toContain('Никнейм')
    expect(text).toContain('Виден другим игрокам на сервере')
    expect((nickname.element as HTMLInputElement).value).toBe('alice')
    expect(nickname.attributes('readonly')).toBeDefined()
    expect(nickname.attributes('aria-labelledby')).toBe(nicknameRow?.get('.settings-row__label').attributes('id'))
  })

  it('builds the password card from four rows, the minimum hint and the submit', async () => {
    const wrapper = await mountPage()
    const card = cardByTitle(wrapper, 'Смена пароля')
    const rows = card.findAll('.settings-row')

    expect(card.findAll('input').map((node) => inputName(node.element))).toEqual(FIELD_NAMES)
    expect(passwordFields(wrapper)).toHaveLength(3)
    expect(rows).toHaveLength(4)
    expect(normalizedText(rows.map((row) => row.get('.settings-row__label').text()).join(' '))).toBe(
      'Текущий пароль Новый пароль Повторите новый пароль Сменить пароль',
    )
    expect(normalizedText(rows[1]?.get('.settings-row__hint').text() ?? '')).toBe('От 8 символов')
    expect(rows[3]?.find('.settings-row__control').text()).toContain('Сменить пароль')
    expect(card.element.contains(submitButton(wrapper).element)).toBe(true)
  })

  it('keeps the submit disabled until the form is valid', async () => {
    const wrapper = await mountPage()
    expect(isDisabled(submitButton(wrapper))).toBe(true)

    await fillForm(wrapper)
    expect(isDisabled(submitButton(wrapper))).toBe(false)
  })

  it('marks the repeat field invalid with the mismatch text and keeps the typed values', async () => {
    const wrapper = await mountPage()
    await fillForm(wrapper, 'oldpassword', 'newpassword', 'different-pass')

    const confirm = fieldByName(wrapper, CONFIRM_FIELD)
    const error = describedElement(wrapper, confirm)

    expect(normalizedText(error.text())).toBe('Пароли не совпадают')
    expect(confirm.attributes('aria-invalid')).toBe('true')
    expect(confirm.element.compareDocumentPosition(error.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(isDisabled(submitButton(wrapper))).toBe(true)
    expect(fieldByName(wrapper, CURRENT_FIELD).element.value).toBe('oldpassword')
    expect(fieldByName(wrapper, NEW_FIELD).element.value).toBe('newpassword')
    expect(confirm.element.value).toBe('different-pass')
  })

  it('rejects a new password equal to the current one and clears the text after the fix', async () => {
    const wrapper = await mountPage()
    await fillForm(wrapper, 'samepassword', 'samepassword')

    expect(normalizedText(wrapper.text())).toContain('Новый пароль совпадает с текущим')
    expect(isDisabled(submitButton(wrapper))).toBe(true)

    await fillForm(wrapper, 'samepassword', 'newpassword')
    expect(normalizedText(wrapper.text())).not.toContain('Новый пароль совпадает с текущим')
  })

  it('requires MIN_PASSWORD_LENGTH for both the current and the new password', async () => {
    const wrapper = await mountPage()
    const short = 'a'.repeat(MIN_PASSWORD_LENGTH - 1)
    const long = 'b'.repeat(MIN_PASSWORD_LENGTH)

    await fillForm(wrapper, short, long, long)
    expect(isDisabled(submitButton(wrapper))).toBe(true)

    await fillForm(wrapper, long, short, short)
    expect(isDisabled(submitButton(wrapper))).toBe(true)

    await fillForm(wrapper, long, 'c'.repeat(MIN_PASSWORD_LENGTH), 'c'.repeat(MIN_PASSWORD_LENGTH))
    expect(isDisabled(submitButton(wrapper))).toBe(false)
  })

  it('locks the submit with a busy state while the request runs and ignores the second submit', async () => {
    let release: () => void = () => {}
    vi.mocked(changePassword).mockImplementationOnce(
      () => new Promise<void>((resolve) => { release = resolve }),
    )
    const wrapper = await mountPage()
    await fillForm(wrapper)

    await wrapper.get('form').trigger('submit')
    await nextTick()

    const button = submitButton(wrapper)
    expect(button.attributes('aria-busy')).toBe('true')
    expect(isDisabled(button)).toBe(true)
    FIELD_NAMES.forEach((name) => {
      expect(fieldByName(wrapper, name).element.value).not.toBe('')
    })

    await wrapper.get('form').trigger('submit')
    expect(changePassword).toHaveBeenCalledTimes(1)

    release()
    await flushPromises()
    expect(changePassword).toHaveBeenCalledTimes(1)
  })

  it('shows the success notice, clears the three fields and refreshes the session', async () => {
    const wrapper = await mountPage()
    await fillForm(wrapper)
    await submitForm(wrapper)

    expect(useNotificationStore().message).toBe('Пароль изменён')
    expect(useNotificationStore().tone).toBe('success')
    expect(getSessionInfo).toHaveBeenCalled()
    FIELD_NAMES.forEach((name) => {
      const field = fieldByName(wrapper, name)
      expect(field.element.value).toBe('')
      expect(field.attributes('placeholder')).toBeTruthy()
    })
    expect(isDisabled(submitButton(wrapper))).toBe(true)
    expect(normalizedText(wrapper.text())).not.toContain(SESSIONS_NOTICE)
  })

  it('shows the server error after the form checks, keeps the values and re-enables the submit', async () => {
    vi.mocked(changePassword).mockRejectedValueOnce(new Error('Неверный текущий пароль'))
    const wrapper = await mountPage()
    await fillForm(wrapper)
    await submitForm(wrapper)

    expect(normalizedText(wrapper.text())).toContain('Неверный текущий пароль')
    expect(fieldByName(wrapper, CURRENT_FIELD).element.value).toBe('oldpassword')
    expect(fieldByName(wrapper, NEW_FIELD).element.value).toBe('newpassword')
    expect(isDisabled(submitButton(wrapper))).toBe(false)
  })

  it('prefers the form errors over the server error', async () => {
    vi.mocked(changePassword).mockRejectedValueOnce(new Error('Ответ сервера'))
    const wrapper = await mountPage()
    await fillForm(wrapper)
    await submitForm(wrapper)

    expect(normalizedText(wrapper.text())).toContain('Ответ сервера')

    await fieldByName(wrapper, CONFIRM_FIELD).setValue('different-pass')

    expect(normalizedText(wrapper.text())).toContain('Пароли не совпадают')
    expect(normalizedText(wrapper.text())).not.toContain('Ответ сервера')
  })

  it('sends the project, the current password and the new one without the repeat', async () => {
    const wrapper = await mountPage()
    await fillForm(wrapper, 'oldpassword', 'newpassword', 'newpassword')
    await submitForm(wrapper)

    expect(changePassword).toHaveBeenCalledWith('proj', 'oldpassword', 'newpassword')
    expect(vi.mocked(changePassword).mock.calls[0]).toHaveLength(3)
  })

  it('submits from the keyboard as an ordinary form: the fields and the submit live in one form', async () => {
    const wrapper = await mountPage()
    const form = wrapper.get('form')
    const submit = submitButton(wrapper)

    expect(submit.attributes('type')).toBe('submit')
    expect(form.element.contains(submit.element)).toBe(true)
    expect(form.findAll('input[type="password"]')).toHaveLength(3)

    await fillForm(wrapper)
    await form.trigger('submit')
    await flushPromises()

    expect(changePassword).toHaveBeenCalledTimes(1)
  })

  it('hides the password form without a session and explains why', async () => {
    setupStores({ session: null })
    const wrapper = await mountPage()

    expect(passwordFields(wrapper)).toHaveLength(0)
    expect(hasSubmitButton(wrapper)).toBe(false)
    expect(normalizedText(wrapper.text())).toContain('Требуется авторизация')
  })

  it('hides the password form for an offline project and explains why', async () => {
    setupStores({ online: false })
    const wrapper = await mountPage()

    expect(passwordFields(wrapper)).toHaveLength(0)
    expect(hasSubmitButton(wrapper)).toBe(false)
    expect(normalizedText(wrapper.text())).toContain('Недоступно в офлайн-режиме')
  })

  it('hides the sessions notice on a form error while the relevant message is shown', async () => {
    const wrapper = await mountPage()
    await fillForm(wrapper, 'oldpassword', 'newpassword', 'different-pass')

    expect(normalizedText(wrapper.text())).toContain('Пароли не совпадают')
    expect(normalizedText(wrapper.text())).not.toContain(SESSIONS_NOTICE)
  })

  it('has no save bar of its own and reuses the shared section cards', async () => {
    const wrapper = await mountPage()

    expect(wrapper.findAll('.settings-section')).toHaveLength(2)
    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)

    await fillForm(wrapper)

    expect(wrapper.find('.settings-save-bar').exists()).toBe(false)
  })
})
