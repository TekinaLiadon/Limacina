import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import type { StepProgressItem } from '@/06-shared'
import LaunchScene from '../LaunchScene.vue'

type LaunchSceneProps = InstanceType<typeof LaunchScene>['$props']

interface ReadinessModelNode {
  id: string
  label: string
  state: string
  reason: string
  tone: string
  isLit: boolean
  action: string | null
}

interface ReadinessModel {
  nodes: ReadinessModelNode[]
}

const readinessModel = (): ReadinessModel => ({
  nodes: ['server', 'java', 'files', 'mods'].map((id) => ({
    id,
    label: id,
    state: 'ready',
    reason: '',
    tone: 'success',
    isLit: true,
    action: null,
  })),
})

const sceneProps = (overrides: Partial<LaunchSceneProps> = {}): LaunchSceneProps => ({
  activeTab: 'login',
  username: 'alice',
  hasSession: true,
  isLoading: false,
  isLaunching: false,
  isCancelPending: false,
  progress: 0,
  steps: [],
  sessionUsernames: [],
  showAuth: false,
  showBack: true,
  projectName: 'Cordelia',
  versionLine: '1.20.1 Fabric',
  serverStatus: null,
  width: 1000,
  readiness: readinessModel(),
  nodes: readinessModel().nodes,
  ...overrides,
} as LaunchSceneProps)

const mountScene = (overrides: Partial<LaunchSceneProps> = {}) =>
  mount(LaunchScene, {
    props: sceneProps(overrides),
    global: {
      stubs: {
        AuthTabsWidget: true,
        LaunchSessionScene: true,
        LaunchProgressScene: true,
        LaunchActionsScene: true,
      },
    },
  })

const mountAssembledScene = (overrides: Partial<LaunchSceneProps> = {}) =>
  mount(LaunchScene, { props: sceneProps(overrides) })

type SceneWrapper = ReturnType<typeof mountAssembledScene>

const playButton = (wrapper: SceneWrapper) =>
  wrapper.findAll('button').find((button) => button.text().trim() === 'Играть')

const accountsDir = (): string => join(process.cwd(), 'src/03-widgets/tabs/accounts')

const launchPlan = (total: number, done: number, active: number | null): StepProgressItem[] =>
  Array.from({ length: total }, (_, index) => {
    const number = index + 1
    return {
      key: `step-${String(number).padStart(2, '0')}`,
      label: `Шаг ${String(number).padStart(2, '0')}`,
      status: number <= done ? 'done' : number === active ? 'active' : 'pending',
      skipped: false,
      untracked: false,
      current: number === active ? 6 : 0,
      total: number === active ? 10 : 0,
      detail: '',
      error: '',
      shownAt: 0,
    }
  })

describe('LaunchScene', () => {
  it('shows the select error while the launcher is idle', () => {
    const wrapper = mountScene({ selectError: 'Нет сохранённых учётных данных' })

    expect(wrapper.get('.launch-scene__error-text').text()).toBe('Нет сохранённых учётных данных')

    wrapper.unmount()
  })

  it('hides the stale select error during the launch progress', () => {
    const wrapper = mountScene({ selectError: 'Нет сохранённых учётных данных', isLaunching: true })

    expect(wrapper.find('.launch-scene__error').exists()).toBe(false)

    wrapper.unmount()
  })
})

describe('LaunchScene readiness state (TC-23)', () => {
  it('TC-23: assembles the readiness state from the compact toolbar above the project banner', () => {
    const wrapper = mountAssembledScene()

    const toolbar = wrapper.get('.home-toolbar')
    const banner = wrapper.get('.project-banner')
    expect(toolbar.element.compareDocumentPosition(banner.element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    wrapper.unmount()
  })

  it('TC-14: keeps the project toolbar with add-profile while the auth form fills the banner', async () => {
    const wrapper = mountScene({ showAuth: true })
    expect(wrapper.find('.project-banner__card--auth').exists()).toBe(true)
    expect(wrapper.find('.home-toolbar').exists()).toBe(true)
    await wrapper.get('.home-toolbar__add').trigger('click')
    expect(wrapper.emitted('add-profile')).toHaveLength(1)
    wrapper.unmount()
  })

  it('TC-23: keeps the play button disabled until an account is selected', () => {
    const withoutAccount = mountAssembledScene({ hasSession: false, username: '' })
    expect(playButton(withoutAccount)?.attributes('disabled')).toBeDefined()
    withoutAccount.unmount()

    const withAccount = mountAssembledScene({ hasSession: true })
    expect(playButton(withAccount)?.attributes('disabled')).toBeUndefined()
    withAccount.unmount()
  })

  it('TC-23: keeps the play button disabled while the launcher server is unavailable', () => {
    const wrapper = mountAssembledScene({ serverOffline: true })

    expect(playButton(wrapper)?.attributes('disabled')).toBeDefined()

    wrapper.unmount()
  })
})

describe('LaunchScene removed account scenes (TC-27, TC-54)', () => {
  it('TC-27: has no legacy account action and session scene files', () => {
    expect(existsSync(join(accountsDir(), 'LaunchActionsScene.vue'))).toBe(false)
    expect(existsSync(join(accountsDir(), 'LaunchSessionScene.vue'))).toBe(false)
  })

  it('TC-54: keeps the account switcher out of the main scene', () => {
    const wrapper = mountAssembledScene()

    expect(wrapper.find('.launch-scene__switcher').exists()).toBe(false)
    expect(wrapper.find('.launch-scene__menu').exists()).toBe(false)

    wrapper.unmount()
  })

  it('TC-54: still renders the session screen for a running game', () => {
    const wrapper = mountAssembledScene({ sessionUsernames: ['alice'] })

    expect(wrapper.text()).toContain('Игра запущена')

    wrapper.unmount()
  })
})

describe('LaunchScene launch flow (TC-9, TC-10, TC-13)', () => {
  it('TC-9: returns to the buttons after cancel and starts a new launch with an empty dial', async () => {
    const wrapper = mountAssembledScene({ isLaunching: true, progress: 46, steps: launchPlan(10, 4, 5) })

    await wrapper.get('.launch-progress-scene__cancel').trigger('click')
    expect(wrapper.emitted('cancel')).toHaveLength(1)

    await wrapper.setProps({ isLaunching: false })
    const play = playButton(wrapper)
    expect(play).toBeDefined()
    await play?.trigger('click')
    expect(wrapper.emitted('launch')).toHaveLength(1)

    await wrapper.setProps({ isLaunching: true, progress: 0, steps: [] })
    expect(wrapper.get('.launch-dial__percent').text()).toBe('0%')
    expect(wrapper.get('.launch-dial__count').text()).toBe('0 из 0')

    wrapper.unmount()
  })

  it('TC-9: keeps the interrupted launch hint and returns to the buttons after cancel', async () => {
    const wrapper = mountAssembledScene({ isLaunching: true, isInterrupted: true, progress: 0, steps: [] })

    expect(wrapper.get('.launch-progress-scene__hint').text()).toContain('Запуск был прерван перезагрузкой окна')

    await wrapper.get('.launch-progress-scene__cancel').trigger('click')
    await wrapper.setProps({ isLaunching: false })

    expect(playButton(wrapper)).toBeDefined()

    wrapper.unmount()
  })

  it('TC-10: keeps the launch error line in the banner and the play button available for a retry', () => {
    const wrapper = mountAssembledScene({
      isLaunching: false,
      loginError: 'Не удалось запустить игру: сервер не отвечает',
    })

    expect(wrapper.get('.launch-scene__error-text').text()).toBe('Не удалось запустить игру: сервер не отвечает')
    const play = playButton(wrapper)
    expect(play).toBeDefined()
    expect(play?.attributes('disabled')).toBeUndefined()

    wrapper.unmount()
  })

  it('shows the full multiline error without ANSI codes and copies it from the top-right button', async () => {
    const error = [
      'Не удалось запустить игру: Игра завершилась до открытия окна (signal: 9 (SIGKILL))',
      '\x1B[m\x1B[33m[11:14:32.259] [main/WARN] [mixin/]: Reference map \'controlling.refmap.json\' could not be read.',
      '\x1B[0m[11:14:32.264] [main/WARN] [mixin/]: Reference map \'citadel.refmap.json\' could not be read.',
    ].join('\n')
    const wrapper = mountAssembledScene({ isLaunching: false, loginError: error })

    const text = wrapper.get('.launch-scene__error-text')
    expect(text.element.textContent).toBe(error.replace(/\x1B\[[0-9;]*[a-zA-Z]/g, ''))
    expect(text.element.textContent?.split('\n')).toHaveLength(3)
    expect(text.element.textContent).not.toContain('\x1B')

    const copy = wrapper.get('.launch-scene__copy')
    expect(copy.text()).toContain('Копировать')
    expect(copy.find('svg').exists()).toBe(true)
    await copy.trigger('click')
    expect(wrapper.emitted('copy-error')).toHaveLength(1)

    wrapper.unmount()
  })

  it('keeps the multiline error text pre-wrapped with the copy button at the top right', () => {
    const source = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/accounts/LaunchScene.vue'), 'utf-8')
    const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
    const { css } = compileString(style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/'), { loadPaths: [process.cwd()] })

    expect(css).toMatch(/\.launch-scene__error-text\s*\{[^}]*white-space:\s*pre-wrap/s)
    expect(css).toMatch(/\.launch-scene__error-text\s*\{[^}]*overflow-wrap:\s*anywhere/s)
    expect(css).toMatch(/\.launch-scene__error-head\s*\{[^}]*justify-content:\s*flex-end/s)
  })

  it('TC-13: switches the banner to the session state when the game is running', () => {
    const wrapper = mountAssembledScene({ isLaunching: false, sessionUsernames: ['alice'] })

    expect(wrapper.get('.project-banner__session').text()).toContain('Игра запущена')
    expect(wrapper.find('.launch-progress-scene').exists()).toBe(false)
    expect(wrapper.find('.project-banner__play').exists()).toBe(false)
    expect(wrapper.get('.project-banner__back').text()).toContain('Назад к аккаунтам')

    wrapper.unmount()
  })
})
