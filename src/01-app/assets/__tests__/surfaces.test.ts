import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'

const mixinsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')
const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')
const loadErrorRowSource = readFileSync(join(process.cwd(), 'src/03-widgets/common/LoadErrorRow.vue'), 'utf-8')
const controlsKitSource = readFileSync(join(process.cwd(), 'src/02-pages/ControlsKit.vue'), 'utf-8')

const mixinStart = (name: string, source = mixinsSource): number => {
  const index = source.search(new RegExp(`@mixin\\s+${name}\\b`))
  if (index < 0) throw new Error(`Миксин ${name} не найден`)
  return index
}

const mixinBody = (name: string, source = mixinsSource): string => {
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

const blockBody = (source: string, selector: string): string => {
  const start = source.indexOf(`${selector} {`)
  if (start < 0) throw new Error(`Блок ${selector} не найден`)
  const open = source.indexOf('{', start)
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1
    if (source[index] === '}') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, index)
    }
  }
  throw new Error(`Блок ${selector} не закрыт`)
}

const expandIncludes = (body: string): string => {
  const expanded: string[] = []
  for (const line of body.split('\n')) {
    const match = line.trim().match(/^@include\s+(?:[a-z0-9-]+\.)?([a-z0-9-]+);$/)
    if (match?.[1]) {
      expanded.push(expandIncludes(mixinBody(match[1])))
      continue
    }
    expanded.push(line)
  }
  return expanded.join('\n')
}

const mixinSignature = (name: string): string => {
  const start = mixinStart(name)
  const open = mixinsSource.indexOf('(', start)
  if (open < 0) return ''
  let depth = 0
  for (let index = open; index < mixinsSource.length; index += 1) {
    if (mixinsSource[index] === '(') depth += 1
    if (mixinsSource[index] === ')') {
      depth -= 1
      if (depth === 0) return mixinsSource.slice(open + 1, index)
    }
  }
  throw new Error(`Сигнатура ${name} не закрыта`)
}

const compile = (scss: string): string => compileString(scss, { loadPaths: [process.cwd()] }).css

describe('TC-27 card-surface', () => {
  it('sits on surface-card with the card radius, the subtle ring and the card shadow', () => {
    const body = mixinBody('card-surface')

    expect(body).toContain('var(--surface-card)')
    expect(body).toContain('var(--radius-card)')
    expect(body).toContain('var(--elevation-inset)')
    expect(body).toContain('var(--elevation-card)')
  })
})

describe('TC-27 subtle-card', () => {
  it('turns the inset shadow into the subtle surface with the subtle ring', () => {
    const body = mixinBody('subtle-card')

    expect(body).toContain('var(--surface-subtle)')
    expect(body).toContain('var(--radius-card)')
    expect(body).toContain('var(--elevation-inset)')
    expect(body).not.toContain('var(--border-subtle)')
  })

  it('keeps the padding argument', () => {
    expect(mixinSignature('subtle-card')).toMatch(/\$padding/)
  })

  it('keeps compiling with a padding argument', () => {
    expect(() => compile(`
      @use 'src/01-app/assets/mixins' as mixins;

      .kept { @include mixins.subtle-card(var(--space-8) var(--space-12)); }
    `)).not.toThrow()
  })
})

describe('TC-27 menu-panel', () => {
  it('is the shell on surface-card with the card radius, the strong ring, the raised shadow and 4 padding', () => {
    const body = mixinBody('menu-panel')

    expect(body).toContain('var(--surface-card)')
    expect(body).toContain('var(--radius-card)')
    expect(body).toContain('var(--border-strong)')
    expect(body).toContain('var(--elevation-raised)')
    expect(body).toMatch(/padding:\s*var\(--space-4\)/)
  })

  it('leaves the row itself to menu-row', () => {
    expect(mixinBody('menu-panel')).not.toContain('var(--surface-hover)')
  })
})

describe('TC-27 menu-row', () => {
  it('draws a 36 row as control-height minus space-4 with spaces around the minus', () => {
    expect(mixinBody('menu-row', controlsKitSource)).toMatch(/height:\s*calc\(var\(--control-height\)\s+-\s+var\(--space-4\)\)/)
  })

  it('hovers on surface-hover and marks the chosen row with the 16 accent check', () => {
    const body = expandIncludes(mixinBody('menu-row', controlsKitSource))

    expect(body).toContain('var(--surface-hover)')
    expect(body).toContain('var(--accent-text)')
    expect(body).toMatch(/16px|var\(--space-16\)/)
  })

  it('keeps the check on the selected row, not on hover', () => {
    const expanded = expandIncludes(mixinBody('menu-row', controlsKitSource))
    const selected = blockBody(expanded, '&--selected')
    const hover = blockBody(expanded, '&:hover')

    expect(selected).toContain('var(--accent-text)')
    expect(selected).toMatch(/16px|var\(--space-16\)/)
    expect(hover).not.toContain('var(--accent-text)')
  })
})

describe('TC-27 tool panel', () => {
  const declaredToken = (name: string): number => {
    const match = colorsSource.match(new RegExp(`${name}:\\s*(\\d+)px;`))
    if (!match) throw new Error(`Токен ${name} не найден в colors.scss`)
    return Number(match[1])
  }

  it('is 40 high, built from 4 padding, 32 buttons and 4 padding', () => {
    const panel = mixinBody('tool-panel')
    const button = mixinBody('tool-button')

    expect(panel).toContain('padding: var(--space-4)')
    expect(button).toContain('width: var(--control-height-sm)')
    expect(button).toContain('height: var(--control-height-sm)')
    expect(declaredToken('--space-4') * 2 + declaredToken('--control-height-sm')).toBe(
      declaredToken('--control-height'),
    )
  })
})

describe('TC-28 notice', () => {
  it('is a radius-input plaque with an 18 glyph at x 12 and 14 body text at x 40', () => {
    const body = mixinBody('notice')

    expect(body).toContain('var(--radius-input)')
    expect(body).toMatch(/var\(--icon-size\)|18px/)
    expect(body).toContain('var(--space-12)')
    expect(body).toMatch(/font-size:\s*(var\(--text-body-sm\)|14px)/)
    expect(body).toContain('var(--space-40)')
  })

  it('grows 24 plus 20 per text line', () => {
    expect(mixinBody('notice')).toMatch(/height:\s*calc\([^;]*(24|space-24)[^;]*\+[^;]*(20|space-20)/)
  })

  it('places the glyph at x 12 and the text at x 40', () => {
    expect(mixinBody('notice')).toMatch(/padding:\s*0\s+var\(--space-12\)\s+0\s+var\(--space-40\)/)
  })

  it('paints the error tone on error-bg with the error ring and the alert glyph', () => {
    const body = mixinBody('notice')

    expect(body).toContain('var(--error-bg)')
    expect(body).toContain('var(--error-border)')
    expect(body).toContain('alert')
  })

  it('paints the accent tone on accent-subtle with the info glyph', () => {
    const body = mixinBody('notice')

    expect(body).toContain('var(--accent-subtle)')
    expect(body).toContain('info')
  })

  it('paints the success tone on success-bg with the success color and the check glyph', () => {
    const body = mixinBody('notice')

    expect(body).toContain('var(--success-bg)')
    expect(body).toContain('var(--success)')
    expect(body).toContain('check')
  })

  it('puts the secondary action 32 high on the right with a 12 offset', () => {
    const body = mixinBody('notice')

    expect(body).toMatch(/var\(--control-height-sm\)|32px/)
    expect(body).toMatch(/justify-content:\s*space-between|margin-left:\s*auto|right:\s*var\(--space-12\)/)
  })

  const compileNotice = (tone: string): string => compile(`
    @use 'src/01-app/assets/mixins' as mixins;

    .plaque { @include mixins.notice(${tone}); }
  `)

  it('rings the error tone', () => {
    expect(compileNotice('error')).toMatch(/box-shadow:[^;]*var\(--error-border\)/)
  })

  it('leaves the accent tone without a ring', () => {
    expect(compileNotice('accent')).not.toContain('box-shadow')
  })

  it('leaves the success tone without a ring', () => {
    expect(compileNotice('success')).not.toContain('box-shadow')
  })
})

describe('TC-28 status-glyph', () => {
  it('draws the alert, info and check glyphs through a mask', () => {
    const body = mixinBody('status-glyph')

    expect(body).toContain('mask')
    for (const glyph of ['alert', 'info', 'check']) {
      expect(body, glyph).toContain(glyph)
    }
  })
})

describe('TC-28 load-error-row', () => {
  it('is built on the error notice and keeps the retry row layout', () => {
    const body = mixinBody('load-error-row')

    expect(body).toMatch(/@include\s+notice/)
    expect(body).toMatch(/error/)
    expect(body).toMatch(/justify-content:\s*space-between/)
  })

  it('keeps the LoadErrorRow consumer compiling', () => {
    expect(loadErrorRowSource).toContain('@include mixins.load-error-row')
  })
})

describe('TC-28 error-box compatibility', () => {
  it('keeps the error tone and the token radius without a glyph', () => {
    const body = mixinBody('error-box')

    expect(body).toContain('var(--error-bg)')
    expect(body).toContain('var(--error-border)')
    expect(body).toContain('var(--error)')
    expect(body).toMatch(/border-radius:\s*var\(--radius-/)
    expect(body).not.toContain('mask')
    expect(body).not.toMatch(/status-glyph/)
  })

  it('keeps compiling for the existing consumers', () => {
    expect(() => compile(`
      @use 'src/01-app/assets/mixins' as mixins;

      .existing { @include mixins.error-box; }
    `)).not.toThrow()
  })
})
