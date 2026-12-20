import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ProjectBanner from '../ProjectBanner.vue'

type NodeId = 'server' | 'java' | 'files' | 'mods'
type RingState = 'ready' | 'not_ready' | 'error' | 'not_needed' | 'checking'
type RingTone = 'success' | 'error' | 'muted' | 'pending'

interface RingNodeFixture {
  id: NodeId
  label: string
  state: RingState
  reason: string
  tone: RingTone
  isLit: boolean
  action: 'project-settings' | null
}

type BannerProps = InstanceType<typeof ProjectBanner>['$props']

const NODE_ORDER: NodeId[] = ['server', 'java', 'files', 'mods']

const READY_LABELS: Record<NodeId, string> = {
  server: 'Сервер онлайн',
  java: 'Java готова',
  files: 'Файлы на месте',
  mods: 'Моды проверены',
}

const makeNode = (id: NodeId, overrides: Partial<RingNodeFixture> = {}): RingNodeFixture => ({
  id,
  label: READY_LABELS[id],
  state: 'ready',
  reason: '',
  tone: 'success',
  isLit: true,
  action: null,
  ...overrides,
})

const makeNodes = (overrides: Partial<Record<NodeId, Partial<RingNodeFixture>>> = {}): RingNodeFixture[] =>
  NODE_ORDER.map((id) => makeNode(id, overrides[id] ?? {}))

const mountBanner = (overrides: Partial<BannerProps> = {}) =>
  mount(ProjectBanner, {
    props: {
      projectName: 'Cordelia',
      versionLine: 'Minecraft 1.21.4 с Fabric',
      serverOffline: false,
      accountName: 'Tekina',
      sessionUsernames: [],
      nodes: makeNodes(),
      width: 1000,
      ...overrides,
    },
    global: {
      stubs: {
        BannerCharacter: true,
      },
    },
  })

type BannerWrapper = ReturnType<typeof mountBanner>

const firstButton = (wrapper: BannerWrapper) => {
  const [button] = wrapper.findAll('button')
  if (!button) throw new Error('В баннере нет кнопок')
  return button
}

describe('ProjectBanner', () => {
  it('shows the project name, the version line and the hint, with the play button anchored', () => {
    const wrapper = mountBanner()

    expect(wrapper.get('.project-banner__title').text()).toBe('Cordelia')
    expect(wrapper.get('.project-banner__version').text()).toBe('Minecraft 1.21.4 с Fabric')
    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    expect(wrapper.get('.project-banner__hint').text()).toBe('Проверка пройдена, можно играть')
    const anchor = wrapper.get('.project-banner__anchor')
    const play = anchor.get('.project-banner__play')
    expect(play.text()).toBe('Играть')
    expect(play.attributes('disabled')).toBeUndefined()
    expect(play.classes()).not.toContain('btn-lg')
    expect(play.classes()).not.toContain('btn-sm')
    expect(firstButton(wrapper).classes()).toContain('project-banner__play')

    wrapper.unmount()
  })

  it('puts add-profile after play and hides it below the 760 banner width', () => {
    const wide = mountBanner({ width: 760 })
    const actions = wide.get('.project-banner__actions')
    const play = actions.get('.project-banner__play')
    const add = actions.get('.project-banner__add-profile')

    expect(add.text()).toBe('Добавить профиль')
    expect(add.classes()).not.toContain('btn-lg')
    expect(add.classes()).not.toContain('btn-sm')
    expect(play.element.compareDocumentPosition(add.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    wide.unmount()

    const narrow = mountBanner({ width: 759 })
    expect(narrow.find('.project-banner__add-profile').exists()).toBe(false)
    narrow.unmount()
  })

  it('shows the blocking hint and the alert above the banner while the server is unavailable', () => {
    const wrapper = mountBanner({ serverOffline: true })

    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    expect(wrapper.get('.project-banner__hint').text()).toBe('Запуск заблокирован, ждём восстановления соединения')

    const alert = wrapper.get('.project-banner__alert')
    expect(alert.text()).toContain('Сервер лаунчера недоступен')
    expect(alert.text()).toContain('Мы продолжаем проверять соединение.')
    const card = wrapper.get('.project-banner__card')
    expect(alert.element.compareDocumentPosition(card.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(wrapper.get('.project-banner__play').attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })

  it('changes the hint while readiness is checking and hides it when there are issues', () => {
    const checking = mountBanner({
      nodes: makeNodes({ java: { state: 'checking', label: 'Проверка', tone: 'pending', isLit: false } }),
    })
    expect(checking.get('.project-banner__hint').text()).toBe('Проверка готовности...')
    checking.unmount()

    const issue = mountBanner({
      nodes: makeNodes({
        java: {
          state: 'not_ready',
          label: 'Java не готова',
          reason: 'Нужна Java 21',
          tone: 'muted',
          isLit: false,
          action: 'project-settings',
        },
      }),
    })
    expect(issue.find('.project-banner__hint').exists()).toBe(false)
    expect(issue.text()).not.toContain('Проверка не пройдена')
    issue.unmount()
  })

  it('does not emit launch from the play button while the server is unavailable', async () => {
    const wrapper = mountBanner({ serverOffline: true })

    await wrapper.get('.project-banner__play').trigger('click')

    expect(wrapper.emitted('launch')).toBeUndefined()

    wrapper.unmount()
  })

  it('uses 20px icons for play, back and add-profile buttons', () => {
    const play = mountBanner()
    expect(play.find('.project-banner__play svg.project-banner__icon').exists()).toBe(true)
    play.unmount()

    const back = mountBanner({ sessionUsernames: ['Tekina'] })
    expect(back.find('.project-banner__back svg.project-banner__icon').exists()).toBe(true)
    back.unmount()

    const add = mountBanner({ width: 900 })
    expect(add.find('.project-banner__add-profile svg.project-banner__icon').exists()).toBe(true)
    add.unmount()

    const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/ProjectBanner.vue'), 'utf-8')
    const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
    const { css } = compileString(style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] })
    expect(css).toMatch(/project-banner__icon[^}]*width:\s*var\(--icon-size-lg\)/s)
  })

  it('shows the launch tooltip at the play button', () => {
    const wrapper = mountBanner()

    expect(wrapper.get('[role="tooltip"]').text()).toBe('Запустить игру')

    wrapper.unmount()
  })

  it('replaces the status, hint and buttons with the session panel and anchors the back button', () => {
    const wrapper = mountBanner({ sessionUsernames: ['Tekina'] })

    const session = wrapper.get('.project-banner__session')
    expect(session.find('.project-banner__session-dot').exists()).toBe(true)
    expect(session.find('.project-banner__session-title').text()).toBe('Игра запущена')
    expect(session.find('.project-banner__session-text').text()).toBe('Tekina играет на Cordelia')
    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    expect(wrapper.find('.project-banner__hint').exists()).toBe(false)
    expect(wrapper.find('.project-banner__play').exists()).toBe(false)

    const anchor = wrapper.get('.project-banner__anchor')
    const back = anchor.get('.project-banner__back')
    expect(back.text()).toContain('Назад к аккаунтам')
    expect(back.classes()).toContain('btn-secondary')
    expect(back.classes()).not.toContain('btn-lg')
    expect(back.classes()).not.toContain('btn-sm')

    wrapper.unmount()
  })

  it('emits back-to-accounts and shows the buttons again', async () => {
    const wrapper = mountBanner({ sessionUsernames: ['Tekina'] })

    await wrapper.get('.project-banner__back').trigger('click')
    expect(wrapper.emitted('back-to-accounts')).toHaveLength(1)

    await wrapper.setProps({ sessionUsernames: [] })
    expect(wrapper.find('.project-banner__play').exists()).toBe(true)
    expect(wrapper.find('.project-banner__session').exists()).toBe(false)

    wrapper.unmount()
  })

  it('keeps long project and account texts in the banner without moving the actions anchor', () => {
    const longName = 'Проект с очень длинным названием, которое должно переноситься на несколько строк и не сдвигать кнопки'
    const longAccount = 'ОченьДлинноеИмяИгрока'
    const longReason = 'Причина неготовности, которая тоже очень длинная и должна переноситься, а не обрезаться'
    const wrapper = mountBanner({
      projectName: longName,
      accountName: longAccount,
      sessionUsernames: [longAccount],
      nodes: makeNodes({ java: { state: 'not_ready', label: 'Java не готова', reason: longReason, tone: 'muted', isLit: false } }),
      width: 700,
    })

    expect(wrapper.get('.project-banner__title').text()).toBe(longName)
    expect(wrapper.get('.project-banner__session-text').text()).toBe(`${longAccount} играет на ${longName}`)
    expect(wrapper.text()).not.toContain(longReason)
    expect(wrapper.get('.project-banner__anchor').find('.project-banner__back').exists()).toBe(true)
    wrapper.unmount()

    const idle = mountBanner({ projectName: longName, width: 700 })
    expect(idle.get('.project-banner__title').text()).toBe(longName)
    expect(idle.get('.project-banner__anchor').find('.project-banner__play').exists()).toBe(true)
    idle.unmount()
  })

  it('shows only the larger character instead of the readiness ring and hides it below 620', () => {
    const wide = mountBanner({ width: 620 })
    expect(wide.find('.project-banner__scene').exists()).toBe(true)
    expect(wide.find('.readiness-ring').exists()).toBe(false)
    expect(wide.find('.readiness-ring__node').exists()).toBe(false)
    expect(wide.find('.readiness-ring__label').exists()).toBe(false)
    expect(wide.find('.readiness-ring__arc').exists()).toBe(false)
    wide.unmount()

    const narrow = mountBanner({ width: 619 })
    expect(narrow.find('.project-banner__scene').exists()).toBe(false)
    expect(narrow.get('.project-banner__card').classes()).toContain('project-banner__card--no-character')
    narrow.unmount()
  })

  it('sizes the banner character column and scene through the home character tokens', () => {
    const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/ProjectBanner.vue'), 'utf-8')
    const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
    const { css } = compileString(style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] })
    const colors = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

    expect(colors).toContain('--home-character-column-width: 384px;')
    expect(colors).toContain('--home-character-size: 280px;')
    expect(css).toMatch(/\.project-banner__card\s*\{[^}]*grid-template-columns:\s*minmax\(0, 1fr\) var\(--home-character-column-width\)/s)
    expect(css).toMatch(/\.project-banner__scene\s*\{[^}]*width:\s*var\(--home-character-size\)/s)
    expect(css).toMatch(/\.project-banner__scene\s*\{[^}]*height:\s*var\(--home-character-size\)/s)
  })
})
