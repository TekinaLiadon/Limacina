import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'

const assetsDir = join(process.cwd(), 'src/01-app/assets')
const mixinsScss = readFileSync(join(assetsDir, 'mixins.scss'), 'utf-8')
const controlsKitScss = readFileSync(join(process.cwd(), 'src/02-pages/ControlsKit.vue'), 'utf-8')

const ruleBody = (selector: string): string => {
  const match = mixinsScss.match(new RegExp(`${selector} \\{([^}]*)\\}`))
  if (!match) throw new Error(`Правило ${selector} не найдено в mixins.scss`)
  return match[1] ?? ''
}

const mixinStart = (name: string, source = mixinsScss): number => {
  const index = source.search(new RegExp(`@mixin\\s+${name}(?=[ (])`))
  if (index < 0) throw new Error(`Миксин ${name} не найден`)
  return index
}

const mixinSignature = (name: string, source = mixinsScss): string => {
  const start = mixinStart(name, source)
  const open = source.indexOf('(', start)
  if (open < 0) return ''
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    const char = source[index]
    if (char === '(') depth += 1
    if (char === ')') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, index)
    }
  }
  throw new Error(`Сигнатура ${name} не закрыта`)
}

const mixinBody = (name: string, source = mixinsScss): string => {
  const start = mixinStart(name, source)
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
  throw new Error(`Тело ${name} не закрыто`)
}

const compile = (include: string): string =>
  compileString(`@use 'mixins' as mixins;\n.probe { ${include} }`, { loadPaths: [assetsDir] }).css

const TEXT_ROLES: Record<string, string[]> = {
  caption: ['--font-body', '--text-caption', '--leading-caption', '--weight-regular', '--tracking-caption'],
  'body-sm': ['--font-body', '--text-body-sm', '--leading-body-sm', '--weight-regular', '--tracking-body'],
  body: ['--font-body', '--text-body', '--leading-body', '--weight-regular', '--tracking-body'],
  button: ['--font-body', '--text-button', '--leading-button', '--weight-medium', '--tracking-body'],
  mono: ['--font-mono', '--text-mono', '--leading-mono', '--weight-regular'],
  'heading-xs': ['--font-display', '--text-heading-xs', '--leading-heading-xs', '--weight-semibold', '--tracking-heading-xs'],
  'heading-sm': ['--font-display', '--text-heading-sm', '--leading-heading', '--weight-medium', '--tracking-heading'],
  title: ['--font-display', '--text-title', '--leading-title', '--weight-semibold', '--tracking-title'],
}

const TEXT_TONES: Record<string, string> = {
  muted: '--login-text-muted',
  secondary: '--login-text-secondary',
  primary: '--login-text-primary',
  error: '--error',
  accent: '--accent-text',
  'on-accent': '--text-on-accent',
}

describe('options panel mixin', () => {
  it('keeps the option title on a single line', () => {
    const title = ruleBody('&__item-title')

    expect(title).toContain('white-space: nowrap')
    expect(title).toContain('text-overflow: ellipsis')
    expect(title).toContain('min-width: 0')
  })
})

describe('role mixin text', () => {
  it('keeps the locked signature', () => {
    expect(mixinSignature('text')).toBe('$role, $tone: secondary, $align: null')
  })

  it.each(Object.entries(TEXT_ROLES))('maps the %s role to typography tokens', (role, tokens) => {
    const css = compile(`@include mixins.text(${role});`)

    for (const token of tokens) {
      expect(css, `${role}: ${token}`).toContain(`var(${token})`)
    }
    expect(css, `${role}: tone по умолчанию`).toContain('color: var(--login-text-secondary)')
    if (role === 'mono') expect(css).toContain('letter-spacing: normal')
  })

  it.each(Object.entries(TEXT_TONES))('maps the %s tone to its color token', (tone, token) => {
    const css = compile(`@include mixins.text(body, ${tone});`)

    expect(css).toContain(`color: var(${token})`)
  })

  it('applies text-align only when alignment is passed', () => {
    expect(compile('@include mixins.text(body-sm, muted, left);')).toContain('text-align: left')
    expect(compile('@include mixins.text(body-sm);')).not.toContain('text-align')
  })

  it('does not repeat declarations for a role', () => {
    const css = compile('@include mixins.text(heading-xs);')
    const body = css.slice(css.indexOf('{') + 1, css.lastIndexOf('}'))
    const declarations = body
      .split(';')
      .map((part) => part.trim().split(':')[0]?.trim())
      .filter((name): name is string => name !== undefined && name !== '')

    expect(declarations.length).toBeGreaterThan(0)
    expect(new Set(declarations).size).toBe(declarations.length)
  })
})

describe('state mixin interactive', () => {
  it('keeps the locked signature', () => {
    expect(mixinSignature('interactive')).toBe('$hover: true, $focus: false, $disabled: true')
  })

  it('paints hover and disabled from tokens by default', () => {
    const css = compile('@include mixins.interactive;')

    expect(css).toContain('.probe:hover:not(:disabled)')
    expect(css).toContain('background: var(--surface-hover)')
    expect(css).toContain('.probe:disabled')
    expect(css).toContain('opacity: 0.5')
    expect(css).toContain('cursor: not-allowed')
    expect(css).not.toContain(':focus-visible')
  })

  it('adds the global focus ring when asked', () => {
    const css = compile('@include mixins.interactive($focus: true);')

    expect(css).toContain('.probe:focus-visible')
    expect(css).toContain('outline: var(--focus-ring)')
    expect(css).toContain('outline-offset: var(--focus-ring-offset)')
  })

  it('turns hover and disabled off', () => {
    const css = compile('@include mixins.interactive($hover: false, $disabled: false);')

    expect(css).not.toContain(':hover')
    expect(css).not.toContain(':disabled')
  })
})

describe('state mixin selected', () => {
  it('expands to active, aria-pressed and aria-selected selectors', () => {
    const body = mixinBody('selected')

    expect(body).toContain('&--active')
    expect(body).toContain("&[aria-pressed='true']")
    expect(body).toContain("&[aria-selected='true']")
  })

  it('forwards its content into every selector', () => {
    const css = compile('@include mixins.selected { color: var(--login-text-primary); }')

    expect(css).toContain('.probe--active')
    expect(css).toContain('.probe[aria-pressed=true]')
    expect(css).toContain('.probe[aria-selected=true]')
    expect(css).toContain('color: var(--login-text-primary)')
  })
})

describe('layout mixins', () => {
  it('truncates single-line text', () => {
    const css = compile('@include mixins.truncate;')

    expect(css).toContain('min-width: 0')
    expect(css).toContain('overflow: hidden')
    expect(css).toContain('white-space: nowrap')
    expect(css).toContain('text-overflow: ellipsis')
  })

  it('makes a scroll area', () => {
    const css = compile('@include mixins.scroll-area;')

    expect(css).toContain('min-height: 0')
    expect(css).toContain('overflow-y: auto')
    expect(css).toContain('scrollbar-width: none')
  })

  it('keeps the locked box signature and draws a centered circle by default', () => {
    expect(mixinSignature('box')).toBe('$size, $radius: var(--radius-circle), $center: true')

    const css = compile('@include mixins.box(var(--nav-cap-size));')

    expect(css).toContain('width: var(--nav-cap-size)')
    expect(css).toContain('height: var(--nav-cap-size)')
    expect(css).toContain('flex-shrink: 0')
    expect(css).toContain('border-radius: var(--radius-circle)')
    expect(css).toContain('display: flex')
    expect(css).toContain('align-items: center')
    expect(css).toContain('justify-content: center')
  })

  it('accepts a radius and turns centering off', () => {
    const css = compile('@include mixins.box(var(--project-key-cover-size), var(--radius-badge), $center: false);')

    expect(css).toContain('border-radius: var(--radius-badge)')
    expect(css).not.toContain('display: flex')
    expect(css).not.toContain('align-items: center')
    expect(css).not.toContain('justify-content: center')
  })

  it('lays out a section head as a space-between flex row', () => {
    const css = compile('@include mixins.section-head;')

    expect(css).toContain('display: flex')
    expect(css).toContain('align-items: center')
    expect(css).toContain('justify-content: space-between')
    expect(css).toContain('gap: var(--space-12)')
  })
})

describe('field mixins', () => {
  it('stacks a field as a left aligned column', () => {
    const css = compile('@include mixins.field;')

    expect(css).toContain('display: flex')
    expect(css).toContain('flex-direction: column')
    expect(css).toContain('gap: var(--space-4)')
    expect(css).toContain('min-width: 0')
    expect(css).toContain('text-align: left')
  })

  it('sets the field label in secondary button text', () => {
    expect(mixinBody('field-label')).toContain('@include text(button, secondary, left)')

    const css = compile('@include mixins.field-label;')

    expect(css).toContain('font-size: var(--text-button)')
    expect(css).toContain('line-height: var(--leading-button)')
    expect(css).toContain('font-weight: var(--weight-medium)')
    expect(css).toContain('color: var(--login-text-secondary)')
    expect(css).toContain('text-align: left')
  })

  it('keeps the field hint signature and paints muted and error tones', () => {
    expect(mixinSignature('field-hint')).toBe('$tone')

    const muted = compile('@include mixins.field-hint(muted);')
    expect(muted).toContain('font-size: var(--text-caption)')
    expect(muted).toContain('line-height: var(--leading-caption)')
    expect(muted).toContain('letter-spacing: var(--tracking-caption)')
    expect(muted).toContain('color: var(--login-text-muted)')
    expect(muted).toContain('text-align: left')
    expect(muted).toContain('overflow-wrap: anywhere')
    expect(compile('@include mixins.field-hint(error);')).toContain('color: var(--error)')
  })
})

describe('caption-hint delegation', () => {
  it('is expressed through text with the muted tone', () => {
    expect(mixinSignature('caption-hint')).toBe('$align: center')
    expect(mixinBody('caption-hint')).toContain('@include text(caption, muted, $align)')
  })

  it('compiles caption typography with the chosen alignment', () => {
    const left = compile('@include mixins.caption-hint(left);')

    expect(left).toContain('font-size: var(--text-caption)')
    expect(left).toContain('line-height: var(--leading-caption)')
    expect(left).toContain('letter-spacing: var(--tracking-caption)')
    expect(left).toContain('color: var(--login-text-muted)')
    expect(left).toContain('text-align: left')
    expect(left).not.toContain('margin')
    expect(compile('@include mixins.caption-hint;')).toContain('text-align: center')
  })

  it('keeps the legacy title and heading mixins', () => {
    expect(mixinBody('title-typography')).toContain('var(--text-title)')
    expect(mixinBody('heading-typography')).toContain('var(--text-heading-sm)')
  })
})

describe('mixin library cleanup', () => {
  it('removes interactive-transition and the page-only mixins from mixins.scss', () => {
    expect(mixinsScss).not.toMatch(/@mixin\s+interactive-transition\b/)
    expect(mixinsScss).not.toMatch(/@mixin\s+menu-row\b/)
    expect(mixinsScss).not.toMatch(/@mixin\s+status-dot\b/)
  })

  it('keeps menu-row and status-dot inside ControlsKit', () => {
    expect(controlsKitScss).toMatch(/@mixin\s+menu-row\b/)
    expect(controlsKitScss).toMatch(/@mixin\s+status-dot\b/)
  })

  it('compiles every new mixin call', () => {
    expect(() =>
      compile(`
        @include mixins.text(title, primary, left);
        @include mixins.interactive($focus: true);
        @include mixins.selected { color: var(--error); }
        @include mixins.truncate;
        @include mixins.scroll-area;
        @include mixins.box(var(--avatar-size-sm));
        @include mixins.section-head;
        @include mixins.field;
        @include mixins.field-label;
        @include mixins.field-hint(error);
        @include mixins.caption-hint(left);
      `),
    ).not.toThrow()
  })
})
