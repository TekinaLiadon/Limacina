import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import AccountMenu from '../AccountMenu.vue'

const ACCOUNTS = ['Tekina', 'Notch', 'Liadon']

interface MenuProps {
  accounts: string[]
  selected: string
  direction: 'up' | 'down'
}

const mountMenu = (props: Partial<MenuProps> = {}) =>
  mount(AccountMenu, {
    props: { accounts: ACCOUNTS, selected: 'Tekina', direction: 'up', ...props },
  })

type MenuWrapper = ReturnType<typeof mountMenu>

const panel = (wrapper: MenuWrapper) => wrapper.find('.account-menu')

const items = (wrapper: MenuWrapper) => wrapper.findAll('[role="menuitem"]')

const accountItems = (wrapper: MenuWrapper) => items(wrapper).slice(0, -1)

const newItem = (wrapper: MenuWrapper) => {
  const list = items(wrapper)
  return list[list.length - 1]
}

const baskets = (wrapper: MenuWrapper) => wrapper.findAll('[aria-label^="Удалить аккаунт"]')

const hoverAccount = async (wrapper: MenuWrapper, index: number): Promise<void> => {
  await accountItems(wrapper)[index]?.trigger('mouseenter')
}

const componentSource = (): string =>
  readFileSync(join(process.cwd(), 'src/03-widgets/frame/AccountMenu.vue'), 'utf-8')

const styleBlock = (): string => {
  const source = componentSource()
  const start = source.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в AccountMenu.vue')
  return source.slice(start)
}

describe('AccountMenu content (TC-21)', () => {
  it('lists every saved account and the last row Ввести новый', () => {
    const labels = items(mountMenu()).map((item) => item.text())

    expect(labels.slice(0, ACCOUNTS.length)).toEqual(ACCOUNTS)
    expect(labels[labels.length - 1]).toBe('Ввести новый')
  })

  it('marks the selected account row with aria-current and a check', () => {
    const wrapper = mountMenu({ selected: 'Notch' })
    const selectedRow = wrapper.find('[aria-current]')

    expect(selectedRow.exists()).toBe(true)
    expect(selectedRow.text()).toContain('Notch')
    expect(selectedRow.find('.account-menu__check').exists()).toBe(true)
  })

  it('fills the selected account row with the current modifier', () => {
    const wrapper = mountMenu({ selected: 'Notch' })

    expect(wrapper.find('[aria-current]').classes()).toContain('account-menu__item--current')
  })

  it('shows no check on the unselected account rows', () => {
    const unselected = accountItems(mountMenu({ selected: 'Notch' })).filter(
      (item) => !item.attributes('aria-current'),
    )

    expect(unselected).toHaveLength(ACCOUNTS.length - 1)
    for (const item of unselected) {
      expect(item.find('.account-menu__check').exists()).toBe(false)
    }
  })

  it('reveals the delete basket only under hover on an unselected row', async () => {
    const wrapper = mountMenu({ selected: 'Tekina' })

    expect(baskets(wrapper)).toHaveLength(0)

    await hoverAccount(wrapper, 1)

    expect(baskets(wrapper)).toHaveLength(1)
  })

  it('hides the basket again when the hover ends', async () => {
    const wrapper = mountMenu({ selected: 'Tekina' })

    await hoverAccount(wrapper, 1)
    expect(baskets(wrapper)).toHaveLength(1)

    await accountItems(wrapper)[1]?.trigger('mouseleave')

    expect(baskets(wrapper)).toHaveLength(0)
  })

  it('keeps the basket away from the selected row on hover', async () => {
    const wrapper = mountMenu({ selected: 'Tekina' })

    await hoverAccount(wrapper, 1)
    expect(baskets(wrapper)).toHaveLength(1)

    await hoverAccount(wrapper, 0)

    expect(baskets(wrapper)).toHaveLength(0)
  })

  it('gives the basket an accessible name with the account name', async () => {
    const wrapper = mountMenu()

    await hoverAccount(wrapper, 1)

    expect(baskets(wrapper)[0]?.attributes('aria-label')).toBe('Удалить аккаунт Notch')
  })

  it('draws the last row as the new-account entry with a plus icon and no identicon', () => {
    const last = newItem(mountMenu())

    expect(last?.text()).toBe('Ввести новый')
    expect(last?.attributes('aria-label')).toBe('Ввести новый аккаунт')
    expect(last?.find('svg').exists()).toBe(true)
    expect(last?.find('.account-menu__identicon').exists()).toBe(false)
  })

  it('is a menu of menuitems', () => {
    const wrapper = mountMenu()

    expect(panel(wrapper).attributes('role')).toBe('menu')
    expect(items(wrapper).length).toBe(ACCOUNTS.length + 1)
  })

  it('keeps the panel 216 wide and rows 44 high on the menu-panel shell', () => {
    const style = styleBlock()

    expect(style).toMatch(/@include\s+(mixins\.)?menu-panel/)
    expect(style).toMatch(/width:\s*216px/)
    expect(style).toMatch(/height:\s*(44px|var\(--nav-row-height\))/)
  })

  it('fills the selected row with accent-active-bg at radius 6', () => {
    const style = styleBlock()

    expect(style).toMatch(/background[^;]*:\s*var\(--accent-active-bg\)/)
    expect(style).toMatch(/border-radius:\s*(6px|var\(--radius-(input|badge)\))/)
  })

  it('paints the basket with delete-text', () => {
    expect(styleBlock()).toMatch(/color:\s*var\(--delete-text\)/)
  })
})

describe('AccountMenu events (TC-21)', () => {
  it('emits open-account with the clicked row name', async () => {
    const wrapper = mountMenu()

    await accountItems(wrapper)[1]?.trigger('click')

    expect(wrapper.emitted('open-account')).toEqual([['Notch']])
  })

  it('emits delete-account with the row name from the basket', async () => {
    const wrapper = mountMenu()

    await hoverAccount(wrapper, 1)
    await baskets(wrapper)[0]?.trigger('click')

    expect(wrapper.emitted('delete-account')).toEqual([['Notch']])
  })

  it('does not emit open-account when the basket is clicked', async () => {
    const wrapper = mountMenu()

    await hoverAccount(wrapper, 1)
    await baskets(wrapper)[0]?.trigger('click')

    expect(wrapper.emitted('delete-account')).toHaveLength(1)
    expect(wrapper.emitted('open-account')).toBeUndefined()
  })

  it('emits enter-new from the last row', async () => {
    const wrapper = mountMenu()

    await newItem(wrapper)?.trigger('click')

    expect(wrapper.emitted('enter-new')).toHaveLength(1)
  })
})

describe('AccountMenu empty list (TC-45)', () => {
  it('shows only the Ввести новый row', () => {
    const wrapper = mountMenu({ accounts: [], selected: '' })

    expect(items(wrapper)).toHaveLength(1)
    expect(items(wrapper)[0]?.text()).toBe('Ввести новый')
  })

  it('has no filled row in the empty menu', () => {
    const wrapper = mountMenu({ accounts: [], selected: '' })

    expect(wrapper.findAll('.account-menu__item--current')).toHaveLength(0)
  })

  it('shows no basket on any row, even under hover', async () => {
    const wrapper = mountMenu({ accounts: [], selected: '' })

    expect(items(wrapper)).toHaveLength(1)
    await items(wrapper)[0]?.trigger('mouseenter')

    expect(baskets(wrapper)).toHaveLength(0)
  })

  it('shows no check and no current row when there is no account', () => {
    const empty = mountMenu({ accounts: [], selected: 'Tekina' })

    expect(empty.findAll('.account-menu__check')).toHaveLength(0)
    expect(empty.find('[aria-current]').exists()).toBe(false)

    const filled = mountMenu({ selected: 'Tekina' })

    expect(filled.findAll('.account-menu__check')).toHaveLength(1)
    expect(filled.find('[aria-current]').exists()).toBe(true)
  })
})

describe('AccountMenu direction (TC-23)', () => {
  it('applies the up modifier when the navigation model says up', () => {
    expect(panel(mountMenu({ direction: 'up' })).classes()).toContain('account-menu--up')
  })

  it('does not apply the up modifier when the navigation model says down', () => {
    const wrapper = mountMenu({ direction: 'down' })

    expect(panel(wrapper).classes()).not.toContain('account-menu--up')
    expect(panel(wrapper).classes()).toContain('account-menu--down')
  })
})

describe('AccountMenu keyboard', () => {
  it('walks the rows with the arrow keys and keeps the active row on the panel', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)

    expect(menu.attributes('aria-activedescendant')).toMatch(/-row-0$/)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    expect(menu.attributes('aria-activedescendant')).toContain('-row-1')

    await menu.trigger('keydown', { key: 'ArrowUp' })
    expect(menu.attributes('aria-activedescendant')).toContain('-row-0')
  })

  it('wraps from the last row to the first with ArrowDown', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)
    const lastIndex = ACCOUNTS.length

    for (let step = 0; step < ACCOUNTS.length; step += 1) {
      await menu.trigger('keydown', { key: 'ArrowDown' })
    }
    expect(menu.attributes('aria-activedescendant')).toContain(`-row-${lastIndex}`)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    expect(menu.attributes('aria-activedescendant')).toContain('-row-0')
  })

  it('opens the active account on Enter', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    await menu.trigger('keydown', { key: 'Enter' })

    expect(wrapper.emitted('open-account')).toEqual([['Notch']])
  })

  it('opens the active account on Space', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    await menu.trigger('keydown', { key: ' ' })

    expect(wrapper.emitted('open-account')).toEqual([['Notch']])
  })

  it('enters a new account from the last row with Enter', async () => {
    const wrapper = mountMenu({ accounts: ['Tekina'], selected: 'Tekina' })
    const menu = panel(wrapper)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    await menu.trigger('keydown', { key: 'Enter' })

    expect(wrapper.emitted('enter-new')).toHaveLength(1)
  })
})

describe('AccountMenu keyboard deletion and focus', () => {
  it('reveals the basket on the keyboard-active row', async () => {
    const wrapper = mountMenu()

    expect(baskets(wrapper)).toHaveLength(0)
    await panel(wrapper).trigger('keydown', { key: 'ArrowDown' })

    expect(baskets(wrapper)).toHaveLength(1)
    expect(baskets(wrapper)[0]?.attributes('aria-label')).toBe('Удалить аккаунт Notch')
  })

  it('deletes the keyboard-active account without opening it', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    await menu.trigger('keydown', { key: 'Delete' })

    expect(wrapper.emitted('delete-account')).toEqual([['Notch']])
    expect(wrapper.emitted('open-account')).toBeUndefined()
  })

  it('does not delete the current account with Delete', async () => {
    const wrapper = mountMenu()

    await panel(wrapper).trigger('keydown', { key: 'Delete' })

    expect(wrapper.emitted('delete-account')).toBeUndefined()
  })

  it('moves focus into the menu panel', () => {
    const wrapper = mount(AccountMenu, {
      attachTo: document.body,
      props: { accounts: ACCOUNTS, selected: 'Tekina', direction: 'up' },
    })
    ;(wrapper.vm as unknown as { focus: () => void }).focus()

    expect(document.activeElement).toBe(panel(wrapper).element)
    wrapper.unmount()
  })
})
