import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { pushEscapeHandler } from '../escapeStack'

const press = (options: KeyboardEventInit = {}): void => {
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true, ...options }))
}

describe('escapeStack', () => {
  let first: Mock<() => void>
  let second: Mock<() => void>

  beforeEach((): void => {
    first = vi.fn<() => void>()
    second = vi.fn<() => void>()
  })

  afterEach((): void => {
    vi.restoreAllMocks()
  })

  it('runs only the topmost handler and removes it for good when released', () => {
    const releaseFirst = pushEscapeHandler(first)
    const releaseSecond = pushEscapeHandler(second)

    press()
    expect(first).not.toHaveBeenCalled()
    expect(second).toHaveBeenCalledTimes(1)

    releaseSecond()
    press()
    expect(first).toHaveBeenCalledTimes(1)

    releaseSecond()
    releaseFirst()
    press()
    expect(first).toHaveBeenCalledTimes(1)
    expect(second).toHaveBeenCalledTimes(1)
  })

  it('ignores a held Escape key so one long press peels a single layer', () => {
    const releaseFirst = pushEscapeHandler(first)
    const releaseSecond = pushEscapeHandler(second)

    press({ repeat: true })
    expect(first).not.toHaveBeenCalled()
    expect(second).not.toHaveBeenCalled()

    press()
    expect(second).toHaveBeenCalledTimes(1)

    releaseSecond()
    releaseFirst()
  })

  it('skips a press another widget already consumed', () => {
    const release = pushEscapeHandler(first)

    const consumed = new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })
    consumed.preventDefault()
    window.dispatchEvent(consumed)
    expect(first).not.toHaveBeenCalled()

    press({ key: 'Enter' })
    expect(first).not.toHaveBeenCalled()

    release()
  })

  it('unbinds the window listener once the last handler is gone and binds it again on demand', () => {
    const add = vi.spyOn(window, 'addEventListener')
    const remove = vi.spyOn(window, 'removeEventListener')

    const release = pushEscapeHandler(first)
    expect(add.mock.calls.filter((call) => call[0] === 'keydown')).toHaveLength(1)

    release()
    expect(remove.mock.calls.filter((call) => call[0] === 'keydown')).toHaveLength(1)
  })

  it('TC-3 keeps the lower handler in the stack while the top one owns Escape', () => {
    const releaseBottom = pushEscapeHandler(first)
    const releaseTop = pushEscapeHandler(second)

    press()
    press()
    expect(second).toHaveBeenCalledTimes(2)
    expect(first).not.toHaveBeenCalled()

    releaseTop()
    press()
    expect(second).toHaveBeenCalledTimes(2)
    expect(first).toHaveBeenCalledTimes(1)

    releaseBottom()
  })
})
