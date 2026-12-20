import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { compileString } from 'sass'
import { mount } from '@vue/test-utils'
import Button from '../Button.vue'

const buttonSource = readFileSync(join(process.cwd(), 'src/06-shared/components/Button.vue'), 'utf-8')
const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const PRIMARY = '&:not(#{$other-variants})'
const PRIMARY_CSS = '.btn:not(.btn-secondary, .btn-quiet, .btn-danger)'

const buttonCss = (): string => {
  const style = buttonSource.match(/<style lang="scss">([\s\S]*?)<\/style>/)?.[1] ?? ''
  return compileString(style).css
}

const cssRule = (css: string, selector: string): string => {
  const start = css.indexOf(`${selector} {`)
  if (start === -1) return ''
  const open = css.indexOf('{', start)
  let depth = 0
  for (let index = open; index < css.length; index += 1) {
    const char = css[index]
    if (char === '{') depth += 1
    if (char === '}') {
      depth -= 1
      if (depth === 0) return css.slice(open + 1, index)
    }
  }
  return ''
}

const tokenValue = (name: string): string => colorsSource.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1]?.trim() ?? ''

const blockIn = (source: string, selector: string): string => {
  const start = source.indexOf(`${selector} {`)
  if (start === -1) return ''
  const open = source.indexOf('{', start + selector.length)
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

const blockBody = (selector: string): string => blockIn(buttonSource, selector)

describe('Button behavior', () => {
  it('renders a native button with the base class, the default slot and type button', () => {
    const wrapper = mount(Button, { slots: { default: 'Готово' } })

    expect(wrapper.element.tagName).toBe('BUTTON')
    expect(wrapper.classes()).toContain('btn')
    expect(wrapper.text()).toBe('Готово')
    expect(wrapper.attributes('type')).toBe('button')
  })

  it('passes the submit type through', () => {
    const wrapper = mount(Button, { props: { type: 'submit' } })

    expect(wrapper.attributes('type')).toBe('submit')
  })

  it('marks a disabled button as disabled', () => {
    const wrapper = mount(Button, { props: { isDisabled: true } })

    expect((wrapper.element as HTMLButtonElement).disabled).toBe(true)
    expect(wrapper.classes()).toContain('disabled')
  })

  it('marks a loading button as disabled and busy and shows the hidden spinner', () => {
    const wrapper = mount(Button, { props: { isLoading: true } })
    const spinner = wrapper.find('.btn__spinner')

    expect((wrapper.element as HTMLButtonElement).disabled).toBe(true)
    expect(wrapper.attributes('aria-busy')).toBe('true')
    expect(wrapper.classes()).toContain('loading')
    expect(spinner.exists()).toBe(true)
    expect(spinner.attributes('aria-hidden')).toBe('true')
  })

  it('fires click on an enabled button', () => {
    const onClick = vi.fn()
    const wrapper = mount(Button, { attrs: { onClick } })
    const element = wrapper.element as HTMLButtonElement

    element.click()

    expect(onClick).toHaveBeenCalledTimes(1)
  })

  it('does not fire click while loading', () => {
    const onClick = vi.fn()
    const wrapper = mount(Button, { attrs: { onClick }, props: { isLoading: true } })
    const element = wrapper.element as HTMLButtonElement

    element.click()

    expect(onClick).not.toHaveBeenCalled()
  })

  it('does not fire click while disabled', () => {
    const onClick = vi.fn()
    const wrapper = mount(Button, { attrs: { onClick }, props: { isDisabled: true } })
    const element = wrapper.element as HTMLButtonElement

    element.click()

    expect(onClick).not.toHaveBeenCalled()
  })
})

describe('Button style contract', () => {
  it('draws the 14px spinner at 2px in the text color', () => {
    const body = blockBody('.btn')

    expect(body).toContain('var(--spinner-size)')
    expect(body).toContain('var(--spinner-border-width)')
    expect(body).toContain('currentcolor')
  })

  it('resolves the spinner tokens to 14px and 2px', () => {
    expect(tokenValue('--spinner-size')).toBe('14px')
    expect(tokenValue('--spinner-border-width')).toBe('2px')
  })

  it('dims the disabled button to 0.5', () => {
    const base = blockBody('.btn').split('&')[0] ?? ''

    expect(blockBody('.btn')).toMatch(/opacity:\s*0\.5/)
    expect(base).not.toBe('')
  })

  it('defines the three heights through the control height tokens', () => {
    const base = blockBody('.btn').split('&')[0] ?? ''

    expect(base).toContain('var(--control-height)')
    expect(blockBody('.btn-sm')).toContain('var(--control-height-sm)')
    expect(blockBody('.btn-lg')).toContain('var(--control-height-lg)')
  })

  it('makes only the primary variant a pill', () => {
    const base = blockBody('.btn').split('&')[0] ?? ''

    expect(base).toContain('var(--radius-input)')
    expect(blockBody(PRIMARY)).toContain('var(--radius-pill)')
  })

  it('paints a button without a variant class as the primary variant', () => {
    const css = buttonCss()
    const primary = cssRule(css, PRIMARY_CSS)

    expect(primary).toContain('background: var(--login-accent)')
    expect(primary).toContain('color: var(--text-on-accent)')
    expect(primary).toContain('border-radius: var(--radius-pill)')
    expect(cssRule(css, `${PRIMARY_CSS}:hover`)).toContain('background: var(--login-accent-hover)')
  })

  it('keeps the secondary, quiet and danger looks off the default variant', () => {
    const primary = cssRule(buttonCss(), PRIMARY_CSS)

    expect(primary).not.toContain('var(--surface-input)')
    expect(primary).not.toContain('var(--surface-light)')
    expect(primary).not.toContain('var(--delete-bg)')
  })

  it('keeps the pill radius off the secondary, quiet and danger variants', () => {
    expect(blockBody('&.btn-secondary')).not.toContain('var(--radius-pill)')
    expect(blockBody('&.btn-quiet')).not.toContain('var(--radius-pill)')
    expect(blockBody('&.btn-danger')).not.toContain('var(--radius-pill)')
  })

  it('paints the primary variant with the accent pair', () => {
    const body = blockBody(PRIMARY)

    expect(body).toMatch(/background:\s*var\(--(?:login-accent|accent-fill)\)/)
    expect(body).toMatch(/color:\s*var\(--(?:text-on-accent|text-on-accent-fill)\)/)
  })

  it('paints the secondary variant on the input surface with a strong ring', () => {
    const body = blockBody('&.btn-secondary')

    expect(body).toContain('var(--surface-input)')
    expect(body).toContain('var(--border-strong)')
  })

  it('paints the quiet variant with the secondary text color', () => {
    expect(blockBody('&.btn-quiet')).toContain('var(--login-text-secondary)')
  })

  it('paints the danger variant with the delete tokens', () => {
    const body = blockBody('&.btn-danger')

    expect(body).toContain('var(--delete-bg)')
    expect(body).toContain('var(--delete-border)')
    expect(body).toContain('var(--delete-text)')
  })

  it('takes the hover colors from tokens', () => {
    expect(blockBody(PRIMARY)).not.toContain('filter: brightness')

    const hover = blockIn(blockBody(PRIMARY), '&:hover')

    expect(hover).toContain('var(--')
  })

  it('paints hover and pressed states of every variant from the sheet 02 tokens', () => {
    const primary = blockBody(PRIMARY)
    const secondary = blockBody('&.btn-secondary')
    const quiet = blockBody('&.btn-quiet')
    const danger = blockBody('&.btn-danger')

    expect(blockIn(primary, '&:hover')).toContain('var(--login-accent-hover)')
    expect(blockIn(primary, '&:active')).toContain('var(--login-accent)')
    expect(blockIn(secondary, '&:hover')).toContain('var(--surface-hover)')
    expect(blockIn(secondary, '&:active')).toContain('var(--surface-active)')
    expect(blockIn(quiet, '&:hover')).toContain('var(--surface-light)')
    expect(blockIn(quiet, '&:active')).toContain('var(--surface-hover)')
    expect(blockIn(danger, '&:hover')).toContain('var(--delete-text)')
    expect(blockIn(danger, '&:active')).toContain('var(--delete-border)')
  })

  it('takes the horizontal paddings of the sheet 02 frame per variant and height', () => {
    const base = blockBody('.btn').split('&')[0] ?? ''

    expect(base).toContain('calc(var(--space-16) + var(--space-2))')
    expect(blockBody(PRIMARY)).toContain('calc(var(--space-20) + var(--space-2))')
    expect(blockBody('&.btn-sm')).toContain('var(--space-12)')
    expect(blockBody(`${PRIMARY}.btn-sm`)).toContain('var(--space-16)')
    expect(blockBody('&.btn-lg')).toContain('calc(var(--space-20) + var(--space-2))')
    expect(blockBody(`${PRIMARY}.btn-lg`)).toContain('calc(var(--space-24) + var(--space-2))')
  })

  it('keeps the focus ring outside the button', () => {
    const focus = blockBody('&:focus-visible')

    expect(focus).toContain('outline-offset: var(--focus-ring-offset)')
    expect(focus).not.toMatch(/outline-offset:\s*-/)
  })

  it('presses the primary and secondary variants with a top inset shadow', () => {
    const primaryActive = blockIn(blockBody(PRIMARY), '&:active')
    const secondaryActive = blockIn(blockBody('&.btn-secondary'), '&:active')

    expect(primaryActive).toContain('inset')
    expect(secondaryActive).toContain('inset')
  })

  it('draws the focus ring only for focus-visible with the offset token', () => {
    const focus = blockBody('&:focus-visible')

    expect(focus).toContain('var(--focus-ring)')
    expect(focus).toContain('var(--focus-ring-offset)')
    expect(blockBody('&:focus')).toBe('')
  })

  it('resolves the focus ring to 2px accent-text with a 2px offset', () => {
    expect(tokenValue('--focus-ring')).toBe('2px solid var(--accent-text)')
    expect(tokenValue('--focus-ring-offset')).toBe('2px')
  })

  it('sizes the small icon at 16 by the sheet 02 frame and the large one by the token', () => {
    expect(buttonSource).not.toContain('var(--icon-size-sm)')
    expect(buttonSource).toContain('var(--icon-size-lg)')
    expect(blockBody('&.btn-sm')).toMatch(/width:\s*16px/)
  })
})
