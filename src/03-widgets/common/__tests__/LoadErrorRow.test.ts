import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import LoadErrorRow from '../LoadErrorRow.vue'

const source = readFileSync(join(process.cwd(), 'src/03-widgets/common/LoadErrorRow.vue'), 'utf-8')

const compiledStyle = (): string => {
  const style = source.slice(source.indexOf('<style'), source.indexOf('</style>'))
  const scss = style.slice(style.indexOf('>') + 1).replace(/@\//g, 'src/')
  return compileString(scss, { loadPaths: [process.cwd()] }).css
}

const ruleBodies = (css: string, selector: string): string[] => {
  const bodies: string[] = []
  let from = 0
  while (from < css.length) {
    const start = css.indexOf(`${selector} {`, from)
    if (start < 0) break
    const open = css.indexOf('{', start)
    let depth = 0
    for (let index = open; index < css.length; index += 1) {
      if (css[index] === '{') depth += 1
      if (css[index] === '}') {
        depth -= 1
        if (depth === 0) {
          bodies.push(css.slice(open + 1, index))
          from = index
          break
        }
      }
    }
  }
  if (bodies.length === 0) throw new Error(`Правило ${selector} не найдено в скомпилированных стилях`)
  return bodies
}

const ruleBody = (css: string, selector: string): string => ruleBodies(css, selector).join('\n')

describe('LoadErrorRow', () => {
  it('renders nothing without a message', () => {
    const wrapper = mount(LoadErrorRow)

    expect(wrapper.find('.load-error-row').exists()).toBe(false)

    wrapper.unmount()
  })

  it('shows the message as an alert with the retry action on the right', () => {
    const wrapper = mount(LoadErrorRow, { props: { message: 'Не удалось загрузить список' } })
    const row = wrapper.get('.load-error-row')

    expect(row.attributes('role')).toBe('alert')
    expect(wrapper.get('.load-error-row__text').text()).toBe('Не удалось загрузить список')
    expect(wrapper.get('button').text()).toContain('Повторить')

    wrapper.unmount()
  })

  it('emits retry when the retry button is pressed', async () => {
    const wrapper = mount(LoadErrorRow, { props: { message: 'Не удалось загрузить список' } })

    await wrapper.get('button').trigger('click')

    expect(wrapper.emitted('retry')).toHaveLength(1)

    wrapper.unmount()
  })

  it('locks the retry button while the retry is already running', async () => {
    const wrapper = mount(LoadErrorRow, { props: { message: 'Не удалось загрузить список', isLoading: true } })
    const button = wrapper.get('button')

    expect(button.attributes('disabled')).toBeDefined()
    expect(button.attributes('aria-busy')).toBe('true')

    await button.trigger('click')
    expect(wrapper.emitted('retry')).toBeUndefined()

    wrapper.unmount()
  })

  it('is the error notice plaque with the alert glyph and the retry on the right', () => {
    const body = ruleBody(compiledStyle(), '.load-error-row')
    const glyph = ruleBody(compiledStyle(), '.load-error-row::before')

    expect(body).toContain('var(--error-bg)')
    expect(body).toContain('var(--error-border)')
    expect(body).toContain('var(--error)')
    expect(body).toMatch(/display:\s*flex/)
    expect(body).toMatch(/justify-content:\s*space-between/)
    expect(glyph).toMatch(/mask-image/)
  })

  it('spaces the text and the retry button by 12', () => {
    const body = ruleBody(compiledStyle(), '.load-error-row')

    expect(body).toMatch(/gap:\s*var\(--space-12\)/)
  })

  it('keeps the classes the other widgets look for', () => {
    expect(source).toContain('class="load-error-row"')
    expect(source).toContain('class="load-error-row__text"')
  })
})
