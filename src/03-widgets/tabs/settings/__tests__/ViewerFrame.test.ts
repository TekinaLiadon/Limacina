import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ViewerFrame from '../ViewerFrame.vue'

const mountFrame = (empty = false) =>
  mount(ViewerFrame, {
    props: { empty },
    slots: {
      default: '<canvas class="fake-canvas" />',
      bottom: '<button type="button" class="fake-bottom">Действие</button>',
    },
  })

describe('ViewerFrame', () => {
  it('renders the viewer block with the model stage', () => {
    const wrapper = mountFrame()

    expect(wrapper.find('.viewer-3d').exists()).toBe(true)
    const stage = wrapper.find('.viewer-3d__stage')
    expect(stage.exists()).toBe(true)
    expect(stage.find('.fake-canvas').exists()).toBe(true)
  })

  it('keeps the zoom pill and the toolbar panel inside the frame over the stage', () => {
    const wrapper = mountFrame()
    const frame = wrapper.find('.viewer-3d')
    const stage = wrapper.find('.viewer-3d__stage')

    expect(frame.findAll('.viewer-3d__pill')).toHaveLength(1)
    expect(frame.findAll('.viewer-3d__panel')).toHaveLength(1)
    expect(stage.find('.viewer-3d__pill').exists()).toBe(false)
    expect(stage.find('.viewer-3d__panel').exists()).toBe(false)
  })

  it('hides the zoom pill and the toolbar panel in the empty viewer', () => {
    const wrapper = mountFrame(true)

    expect(wrapper.find('.viewer-3d').classes()).toContain('viewer-3d--empty')
    expect(wrapper.find('.viewer-3d__pill').exists()).toBe(false)
    expect(wrapper.find('.viewer-3d__panel').exists()).toBe(false)
  })

  it('renders the bottom slot outside the model stage', () => {
    const wrapper = mountFrame()

    expect(wrapper.find('.fake-bottom').exists()).toBe(true)
    expect(wrapper.find('.viewer-3d__stage .fake-bottom').exists()).toBe(false)
  })

  it('forwards the fullscreen request of the panel', async () => {
    const wrapper = mountFrame()

    await wrapper.find('[aria-label="Развернуть на весь экран"]').trigger('click')

    expect(wrapper.emitted('toggle-fullscreen')).toHaveLength(1)
  })
})
