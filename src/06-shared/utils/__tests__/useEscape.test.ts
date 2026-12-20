import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick, ref, type Ref } from 'vue'
import { mount } from '@vue/test-utils'
import { useEscape } from '../useEscape'

const pressEscape = (init: KeyboardEventInit = {}): void => {
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', ...init }))
}

const mountHost = (active: Ref<boolean> | (() => boolean), handler: () => void) =>
  mount(defineComponent({
    setup() {
      useEscape(typeof active === 'function' ? active : (): boolean => active.value, handler)
      return (): ReturnType<typeof h> => h('div')
    },
  }))

describe('useEscape', () => {
  it('runs the handler on Escape while the owner is active, from the first press', () => {
    const handler = vi.fn()
    const wrapper = mountHost((): boolean => true, handler)

    pressEscape()
    expect(handler).toHaveBeenCalledTimes(1)

    wrapper.unmount()
  })

  it('ignores Escape while the owner is inactive and follows its state', async () => {
    const handler = vi.fn()
    const active = ref(false)
    const wrapper = mountHost(active, handler)

    pressEscape()
    expect(handler).not.toHaveBeenCalled()

    active.value = true
    await nextTick()
    pressEscape()
    expect(handler).toHaveBeenCalledTimes(1)

    active.value = false
    await nextTick()
    pressEscape()
    expect(handler).toHaveBeenCalledTimes(1)

    wrapper.unmount()
  })

  it('gives Escape to the topmost active owner only', async () => {
    const bottom = vi.fn()
    const top = vi.fn()
    const topActive = ref(true)
    const bottomWrapper = mountHost((): boolean => true, bottom)
    const topWrapper = mountHost(topActive, top)

    pressEscape()
    expect(top).toHaveBeenCalledTimes(1)
    expect(bottom).not.toHaveBeenCalled()

    topActive.value = false
    await nextTick()
    pressEscape()
    expect(top).toHaveBeenCalledTimes(1)
    expect(bottom).toHaveBeenCalledTimes(1)

    bottomWrapper.unmount()
    topWrapper.unmount()
  })

  it('skips an Escape another widget already consumed', () => {
    const handler = vi.fn()
    const wrapper = mountHost((): boolean => true, handler)

    pressEscape({ cancelable: true })
    expect(handler).toHaveBeenCalledTimes(1)

    const consumed = new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })
    consumed.preventDefault()
    window.dispatchEvent(consumed)
    expect(handler).toHaveBeenCalledTimes(1)

    wrapper.unmount()
  })

  it('stops owning Escape after the owner unmounts', () => {
    const handler = vi.fn()
    const wrapper = mountHost((): boolean => true, handler)

    wrapper.unmount()
    pressEscape()

    expect(handler).not.toHaveBeenCalled()
  })
})
