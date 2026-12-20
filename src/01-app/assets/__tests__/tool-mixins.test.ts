import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ToolIconButton from '@/03-widgets/tabs/settings/ToolIconButton.vue'

const mixinsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')
const toolIconButtonSource = readFileSync(join(process.cwd(), 'src/03-widgets/tabs/settings/ToolIconButton.vue'), 'utf-8')

const blockIn = (source: string, selector: string): string => {
  const start = source.indexOf(`${selector} {`)
  if (start === -1) return ''
  const open = source.indexOf('{', start)
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    const char = source[index]
    if (char === '{') depth += 1
    if (char === '}') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, index)
    }
  }
  return ''
}

const mixinBody = (name: string): string => blockIn(mixinsSource, `@mixin ${name}`)

describe('tool-button mixin', () => {
  it('keeps the 32 by 32 frame with the card radius', () => {
    const body = mixinBody('tool-button')

    expect(body).toContain('width: var(--control-height-sm)')
    expect(body).toContain('height: var(--control-height-sm)')
    expect(body).toContain('var(--radius-card)')
  })

  it('paints rest, hover and active states from tokens', () => {
    const body = mixinBody('tool-button')

    expect(body).toContain('var(--login-text-secondary)')
    expect(body).toContain('var(--surface-hover)')
    expect(body).toContain('var(--login-text-primary)')
    expect(body).toContain('var(--accent-active-bg)')
    expect(body).toContain('var(--accent-text)')
  })

  it('paints hover with the hover surface and the primary text', () => {
    const hover = blockIn(mixinBody('tool-button'), '&:hover:not(:disabled)')

    expect(hover).toContain('var(--surface-hover)')
    expect(hover).toContain('var(--login-text-primary)')
  })

  it('paints the active modifier with the accent pair and the inset ring', () => {
    const active = blockIn(mixinBody('tool-button'), '&--active')

    expect(active).toContain('var(--accent-active-bg)')
    expect(active).toContain('var(--accent-text)')
    expect(active).toContain('var(--elevation-inset)')
  })

  it('fades the disabled button to 0.4', () => {
    expect(mixinBody('tool-button')).toMatch(/opacity:\s*0\.4/)
  })

  it('sizes the icon at 16 by the sheet 02 frame', () => {
    const body = mixinBody('tool-button')

    expect(body).toContain('16px')
    expect(body).not.toContain('var(--icon-size-sm)')
  })
})

describe('tool-panel mixin', () => {
  it('sits on the subtle surface with the card radius and the control height', () => {
    const body = mixinBody('tool-panel')

    expect(body).toContain('var(--surface-subtle)')
    expect(body).toContain('var(--radius-card)')
    expect(body).toMatch(/height:\s*var\(--control-height\)/)
  })

  it('keeps the 4px padding and the subtle ring', () => {
    const body = mixinBody('tool-panel')

    expect(body).toContain('padding: var(--space-4)')
    expect(body).toContain('var(--border-subtle)')
  })
})

describe('tool-divider mixin', () => {
  it('draws a 1px line at the control height in the subtle border color', () => {
    const body = mixinBody('tool-divider')

    expect(body).toContain('width: 1px')
    expect(body).toContain('height: var(--control-height-sm)')
    expect(body).toContain('background: var(--border-subtle)')
  })
})

describe('ToolIconButton consumer', () => {
  it('still includes tool-button', () => {
    expect(toolIconButtonSource).toContain('@include mixins.tool-button')
  })

  it('keeps the accessible name and the click emit', () => {
    expect(toolIconButtonSource).toContain(':aria-label="props.label"')
    expect(toolIconButtonSource).toContain('defineEmits<{')
    expect(toolIconButtonSource).toContain('click: []')
    expect(toolIconButtonSource).toContain("emit('click')")
  })

  it('exposes the label as the accessible name and emits click', async () => {
    const wrapper = mount(ToolIconButton, { props: { label: 'Добавить' } })

    expect(wrapper.get('button.tool-icon-button').attributes('aria-label')).toBe('Добавить')
    await wrapper.get('button.tool-icon-button').trigger('click')
    expect(wrapper.emitted('click')).toHaveLength(1)
  })
})
