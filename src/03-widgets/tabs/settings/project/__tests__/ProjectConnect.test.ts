import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ProjectConnect from '../ProjectConnect.vue'

const mountConnect = (props: Record<string, unknown> = {}) =>
  mount(ProjectConnect, {
    props: {
      url: '',
      isLoading: false,
      ...props,
    },
  })

describe('ProjectConnect', () => {
  it('asks the page for the connect url from the address row', async () => {
    const wrapper = mountConnect()

    await wrapper.find('.project-connect__get-btn').trigger('click')

    expect(wrapper.emitted('get')).toHaveLength(1)
  })

  it('renders the url in the field with a copy action once it is loaded', async () => {
    const wrapper = mountConnect({ url: 'limacina://connect?host=example' })

    expect((wrapper.find('input').element as HTMLInputElement).value).toBe('limacina://connect?host=example')

    await wrapper.find('.project-connect__copy-btn').trigger('click')

    expect(wrapper.emitted('copy')).toHaveLength(1)
  })

  it('blocks the request while the url is loading', () => {
    const wrapper = mountConnect({ isLoading: true })

    expect(wrapper.find('.project-connect__get-btn').attributes('disabled')).toBeDefined()
  })

  it('renders the long url in a wider readonly field with its full value available on hover', () => {
    const url = 'limacina://connect?host=minecraft.example.com&port=25565&project=Cordelia'
    const wrapper = mountConnect({ url })
    const rows = wrapper.findAll('.settings-row')
    const input = wrapper.find('input')

    expect(rows[1]?.classes()).toContain('settings-row--wide')
    expect(input.attributes('readonly')).toBeDefined()
    expect(input.attributes('disabled')).toBeUndefined()
    expect(input.attributes('title')).toBe(url)
    expect((input.element as HTMLInputElement).value).toBe(url)
  })

  it('keeps the row hints from the frame', () => {
    const wrapper = mountConnect()
    const text = wrapper.text().replace(/\s+/g, ' ')

    expect(text).toContain('Выдаёт сервер лаунчера')
    expect(text).toContain('Отправьте ссылку игрокам, они добавят сервер через Добавить профиль')
  })
})
