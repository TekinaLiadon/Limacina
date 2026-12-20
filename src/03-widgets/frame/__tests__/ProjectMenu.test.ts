import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ProjectMenu from '../ProjectMenu.vue'

const PROJECTS = ['Cordelia', 'Sunhaven', 'Sandbox']

interface MenuProps {
  projects: string[]
  current: string
  direction: 'up' | 'down'
  serverOnline: boolean
  offlineProfile?: boolean
}

const mountMenu = (props: Partial<MenuProps> = {}) =>
  mount(ProjectMenu, {
    props: { projects: PROJECTS, current: 'Cordelia', direction: 'up', serverOnline: true, ...props },
  })

type MenuWrapper = ReturnType<typeof mountMenu>

const panel = (wrapper: MenuWrapper) => wrapper.find('.project-menu')

const items = (wrapper: MenuWrapper) => wrapper.findAll('[role="menuitem"]')

const statuses = (wrapper: MenuWrapper) => wrapper.findAll('.project-menu__status')

const styleBlock = (): string => {
  const source = readFileSync(join(process.cwd(), 'src/03-widgets/frame/ProjectMenu.vue'), 'utf-8')
  const start = source.indexOf('<style')
  if (start < 0) throw new Error('Стилевой блок не найден в ProjectMenu.vue')
  return source.slice(start)
}

describe('ProjectMenu content (TC-22)', () => {
  it('lists every project row', () => {
    const labels = items(mountMenu()).map((item) => item.text())

    expect(labels).toHaveLength(PROJECTS.length)
    for (const project of PROJECTS) {
      expect(labels.some((label) => label.includes(project))).toBe(true)
    }
  })

  it('marks the current project with aria-current and a check', () => {
    const wrapper = mountMenu({ current: 'Sunhaven' })
    const currentRow = wrapper.find('[aria-current]')

    expect(currentRow.exists()).toBe(true)
    expect(currentRow.text()).toContain('Sunhaven')
    expect(currentRow.find('.project-menu__check').exists()).toBe(true)
  })

  it('fills the current project row with the current modifier', () => {
    const wrapper = mountMenu({ current: 'Sunhaven' })

    expect(wrapper.find('[aria-current]').classes()).toContain('project-menu__item--current')
  })

  it('shows no check on the other projects', () => {
    const others = items(mountMenu({ current: 'Sunhaven' })).filter(
      (item) => !item.attributes('aria-current'),
    )

    expect(others).toHaveLength(PROJECTS.length - 1)
    for (const item of others) {
      expect(item.find('.project-menu__check').exists()).toBe(false)
    }
  })

  it('shows Сервер онлайн only on the current project', () => {
    const wrapper = mountMenu({ current: 'Cordelia', serverOnline: true })

    expect(statuses(wrapper)).toHaveLength(1)
    expect(statuses(wrapper)[0]?.text()).toBe('Сервер онлайн')
    expect(wrapper.find('[aria-current] .project-menu__status').exists()).toBe(true)
  })

  it('says Сервер недоступен on the current project when the server is offline', () => {
    const wrapper = mountMenu({ current: 'Sunhaven', serverOnline: false })

    expect(statuses(wrapper)).toHaveLength(1)
    expect(statuses(wrapper)[0]?.text()).toBe('Сервер недоступен')
    expect(wrapper.find('[aria-current]').text()).toContain('Сервер недоступен')
  })

  it('shows Локальный профиль instead of a server status for an offline profile', () => {
    const wrapper = mountMenu({ current: 'Cordelia', serverOnline: false, offlineProfile: true })

    expect(statuses(wrapper)).toHaveLength(1)
    expect(statuses(wrapper)[0]?.text()).toBe('Локальный профиль')
    expect(wrapper.text()).not.toContain('Сервер недоступен')
  })

  it('leaves the status row empty on the other projects', () => {
    const wrapper = mountMenu({ current: 'Cordelia', serverOnline: true })
    const others = items(wrapper).filter((item) => !item.attributes('aria-current'))

    expect(statuses(wrapper)).toHaveLength(1)
    for (const item of others) {
      expect(item.find('.project-menu__status').exists()).toBe(false)
    }
  })

  it('shows the default cover thumbnail with radius 6 for every project', () => {
    const wrapper = mountMenu()
    const covers = wrapper.findAll('.project-menu__cover')
    const style = styleBlock()

    expect(covers).toHaveLength(PROJECTS.length)
    for (const cover of covers) {
      expect(cover.element.tagName).toBe('IMG')
      expect(cover.attributes('src')).toBeTruthy()
      expect(cover.attributes('alt')).toBe('')
      expect(cover.attributes('aria-hidden')).toBe('true')
    }
    expect(style).toMatch(/width:\s*36px/)
    expect(style).toMatch(/height:\s*36px/)
    expect(style).toMatch(/border-radius:\s*(6px|var\(--radius-badge\))/)
    expect(style).toMatch(/object-fit:\s*cover/)
  })

  it('draws the project name with a status line under it', () => {
    const wrapper = mountMenu({ current: 'Cordelia' })

    expect(wrapper.find('.project-menu__title').exists()).toBe(true)
    expect(wrapper.find('[aria-current] .project-menu__status').exists()).toBe(true)
  })

  it('is a menu of menuitems', () => {
    expect(panel(mountMenu()).attributes('role')).toBe('menu')
  })

  it('keeps the panel 216 wide and rows 56 high on the menu-panel shell', () => {
    const style = styleBlock()

    expect(style).toMatch(/@include\s+(mixins\.)?menu-panel/)
    expect(style).toMatch(/width:\s*216px/)
    expect(style).toMatch(/height:\s*56px/)
  })

  it('draws the project name strong and the status as a caption', () => {
    const style = styleBlock()

    expect(style).toMatch(/&__title\s*{[^}]*font-weight:\s*var\(--weight-(semibold|bold|700)\)/)

    expect(style).toMatch(/&__status\s*{[^}]*font-size:\s*var\(--text-caption\)/)
  })
})

describe('ProjectMenu events (TC-22)', () => {
  it('emits select-project with the clicked project name', async () => {
    const wrapper = mountMenu()

    await items(wrapper)[1]?.trigger('click')

    expect(wrapper.emitted('select-project')).toEqual([['Sunhaven']])
  })

  it('emits select-project for the current project too', async () => {
    const wrapper = mountMenu()

    await items(wrapper)[0]?.trigger('click')

    expect(wrapper.emitted('select-project')).toEqual([['Cordelia']])
  })
})

describe('ProjectMenu empty list (TC-43)', () => {
  it('renders no rows when there are no projects', () => {
    expect(items(mountMenu())).toHaveLength(PROJECTS.length)
    expect(items(mountMenu({ projects: [], current: '' }))).toHaveLength(0)
  })

  it('emits no project selection without projects', async () => {
    const empty = mountMenu({ projects: [], current: '' })

    await empty.find('.project-menu').trigger('click')

    expect(empty.emitted('select-project')).toBeUndefined()

    const filled = mountMenu()
    await items(filled)[0]?.trigger('click')

    expect(filled.emitted('select-project')).toEqual([['Cordelia']])
  })

  it('has no current row and no server status without projects', () => {
    const empty = mountMenu({ projects: [], current: 'Cordelia' })

    expect(empty.find('[aria-current]').exists()).toBe(false)
    expect(statuses(empty)).toHaveLength(0)

    const filled = mountMenu({ current: 'Cordelia', serverOnline: true })

    expect(filled.find('[aria-current]').exists()).toBe(true)
    expect(statuses(filled)).toHaveLength(1)
  })
})

describe('ProjectMenu direction (TC-23)', () => {
  it('applies the up modifier when the navigation model says up', () => {
    expect(panel(mountMenu({ direction: 'up' })).classes()).toContain('project-menu--up')
  })

  it('does not apply the up modifier when the navigation model says down', () => {
    const wrapper = mountMenu({ direction: 'down' })

    expect(panel(wrapper).classes()).not.toContain('project-menu--up')
    expect(panel(wrapper).classes()).toContain('project-menu--down')
  })
})

describe('ProjectMenu keyboard', () => {
  it('walks the rows with the arrow keys and keeps the active row on the panel', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)

    expect(menu.attributes('aria-activedescendant')).toMatch(/-row-0$/)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    expect(menu.attributes('aria-activedescendant')).toMatch(/-row-1$/)

    await menu.trigger('keydown', { key: 'ArrowUp' })
    expect(menu.attributes('aria-activedescendant')).toMatch(/-row-0$/)
  })

  it('wraps from the last row to the first with ArrowDown', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)
    const lastIndex = PROJECTS.length - 1

    for (let step = 0; step < lastIndex; step += 1) {
      await menu.trigger('keydown', { key: 'ArrowDown' })
    }
    expect(menu.attributes('aria-activedescendant')).toMatch(new RegExp(`-row-${lastIndex}$`))

    await menu.trigger('keydown', { key: 'ArrowDown' })
    expect(menu.attributes('aria-activedescendant')).toMatch(/-row-0$/)
  })

  it('selects the active project on Enter', async () => {
    const wrapper = mountMenu()
    const menu = panel(wrapper)

    await menu.trigger('keydown', { key: 'ArrowDown' })
    await menu.trigger('keydown', { key: 'Enter' })

    expect(wrapper.emitted('select-project')).toEqual([['Sunhaven']])
  })

  it('has no active row to confirm when there are no projects', async () => {
    const wrapper = mountMenu({ projects: [], current: '' })
    const menu = panel(wrapper)

    await menu.trigger('keydown', { key: 'Enter' })

    expect(wrapper.emitted('select-project')).toBeUndefined()
    expect(menu.attributes('aria-activedescendant')).toBeUndefined()
  })
})

 describe('ProjectMenu focus', () => {
  it('moves focus into the menu panel', () => {
    const wrapper = mount(ProjectMenu, {
      attachTo: document.body,
      props: { projects: PROJECTS, current: 'Cordelia', direction: 'up', serverOnline: true },
    })
    ;(wrapper.vm as unknown as { focus: () => void }).focus()

    expect(document.activeElement).toBe(panel(wrapper).element)
    wrapper.unmount()
  })
})
