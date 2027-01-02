import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { compileString } from 'sass'
import { describe, expect, it } from 'vitest'

const mixinsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/mixins.scss'), 'utf-8')
const colorsSource = readFileSync(join(process.cwd(), 'src/01-app/assets/colors.scss'), 'utf-8')

const tokenValue = (name: string): string => {
  const match = colorsSource.match(new RegExp(`--${name}:\\s*([^;]+);`))
  if (!match) throw new Error(`Токен --${name} не найден в colors.scss`)
  return (match[1] ?? '').trim()
}

const mixinStart = (name: string, source = mixinsSource): number => {
  const index = source.search(new RegExp(`@mixin\\s+${name}\\b`))
  if (index < 0) throw new Error(`Миксин ${name} не найден`)
  return index
}

const mixinSignature = (name: string, source = mixinsSource): string => {
  const start = mixinStart(name, source)
  const open = source.indexOf('(', start)
  if (open < 0) return ''
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '(') depth += 1
    if (source[index] === ')') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, index)
    }
  }
  throw new Error(`Сигнатура ${name} не закрыта`)
}

const mixinBody = (name: string, source = mixinsSource): string => {
  const start = mixinStart(name, source)
  const open = source.indexOf('{', start)
  let depth = 0
  for (let index = open; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1
    if (source[index] === '}') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, index)
    }
  }
  throw new Error(`Тело ${name} не закрыто`)
}

const controlsKitSource = readFileSync(join(process.cwd(), 'src/02-pages/ControlsKit.vue'), 'utf-8')

const sliderMixins = ['slider-header', 'slider-track', 'slider-fill', 'slider-thumb-core', 'slider-input']
  .map((name) => mixinBody(name))
  .join('\n')

const compile = (scss: string): string => compileString(scss, { loadPaths: [process.cwd()] }).css

describe('TC-22 badge', () => {
  const body = mixinBody('badge')
  const signature = mixinSignature('badge')

  it('draws a 22 high rectangle with the badge radius, 12 side padding and caption text', () => {
    expect(body).toMatch(/height:\s*calc\(var\(--badge-size\)\s*\+\s*2px\)/)
    expect(body).toMatch(/border-radius:\s*var\(--radius-badge\)/)
    expect(body).toMatch(/padding:\s*0\s+var\(--space-12\)/)
    expect(body).toMatch(/font-size:\s*var\(--text-caption\)/)
  })

  it('is exactly 22 high', () => {
    expect(tokenValue('badge-size')).toBe('20px')
    expect(body).toMatch(/height:\s*calc\(var\(--badge-size\)\s*\+\s*2px\)/)
  })

  it('puts the 8 dot first with a 14 gap', () => {
    expect(tokenValue('indicator-dot-size')).toBe('8px')
    expect(body).toMatch(/@if \$dot[\s\S]{0,200}&::before/)
    expect(body).toMatch(/&::before[\s\S]{0,200}width:\s*var\(--indicator-dot-size\)/)
    expect(body).toMatch(/&::before[\s\S]{0,200}flex-shrink:\s*0/)
    expect(body).toMatch(/gap:\s*14px/)
  })

  it('keeps the color first and adds tone and dot as optional parameters', () => {
    expect(signature).toMatch(/^\s*\$color/)
    expect(signature).toMatch(/\$tone\s*:/)
    expect(signature).toMatch(/\$dot\s*:/)
    for (const tone of ['neutral', 'accent', 'success', 'error', 'quiet']) {
      expect(body, tone).toContain(tone)
    }
  })

  it.each([
    ['neutral', '--surface-light'],
    ['accent', '--accent-active-bg'],
    ['success', '--success-bg'],
    ['error', '--error-bg'],
  ])('paints the %s tone from tokens', (tone, token) => {
    expect(body).toMatch(new RegExp(`${tone}[\\s\\S]{0,140}var\\(${token}\\)`))
  })

  it('paints the quiet tone transparent with the muted text', () => {
    expect(body).toMatch(/quiet[\s\S]{0,140}background:\s*transparent/)
    expect(body).toMatch(/quiet[\s\S]{0,140}var\(--login-text-muted\)/)
  })

  it('takes every tone color from tokens', () => {
    expect(body).toMatch(/var\(--/)
    expect(body).not.toMatch(/#[0-9a-f]{3,8}\b/i)
  })
})

describe('TC-23 badge-count', () => {
  const body = mixinBody('badge-count')
  const signature = mixinSignature('badge-count')

  it('is 20 high, at least 20 wide, pill shaped with 4 side padding', () => {
    expect(tokenValue('badge-size')).toBe('20px')
    expect(body).toMatch(/height:\s*(var\(--badge-size\)|20px)/)
    expect(body).toMatch(/min-width:\s*var\(--badge-size\)/)
    expect(body).toMatch(/padding:\s*0\s+var\(--space-4\)/)
    expect(body).toMatch(/border-radius:\s*var\(--radius-pill\)/)
  })

  it('keeps its shape for 99+', () => {
    expect(body).not.toMatch(/(^|\n)\s*width\s*:/)
    expect(body).toMatch(/min-width:\s*var\(--badge-size\)/)
  })

  it('keeps background and color and adds the tone as an optional parameter', () => {
    expect(signature).toMatch(/^\s*\$background/)
    expect(signature).toMatch(/\$color/)
    expect(signature).toMatch(/\$tone\s*:/)
    for (const tone of ['neutral', 'accent', 'fill']) {
      expect(body, tone).toContain(tone)
    }
  })

  it('draws the subtle ring only on the neutral tone', () => {
    expect(body).toMatch(/neutral[\s\S]{0,240}var\(--elevation-inset\)/)
    expect(body.match(/var\(--elevation-inset\)/g) ?? []).toHaveLength(1)
  })

  it.each([
    ['accent', '--accent-active-bg'],
    ['fill', '--login-accent'],
  ])('paints the %s tone from tokens', (tone, token) => {
    expect(body).toMatch(new RegExp(`${tone}[\\s\\S]{0,140}var\\(${token}\\)`))
  })

  it('takes every tone color from tokens', () => {
    expect(body).not.toMatch(/#[0-9a-f]{3,8}\b/i)
  })
})

describe('TC-24 status-dot', () => {
  const body = (): string => mixinBody('status-dot', controlsKitSource)
  const signature = (): string => mixinSignature('status-dot', controlsKitSource)

  it('draws the 8 dot with a 6 gap to the 14 label', () => {
    expect(tokenValue('indicator-dot-size')).toBe('8px')
    expect(body()).toMatch(/var\(--indicator-dot-size\)/)
    expect(body()).toMatch(/gap:\s*(6px|var\(--space-6\))/)
    expect(body()).toMatch(/font-size:\s*(var\(--text-body-sm\)|14px)/)
  })

  it('takes the tone as a parameter and knows four tones', () => {
    expect(signature()).toMatch(/\$tone/)
    for (const tone of ['success', 'error', 'accent', 'muted']) {
      expect(body(), tone).toContain(tone)
    }
  })

  it.each([
    ['success', '--success'],
    ['error', '--error'],
    ['accent', '--accent-text'],
    ['muted', '--login-text-muted'],
  ])('paints the %s dot from tokens', (tone, token) => {
    expect(body()).toMatch(new RegExp(`${tone}[\\s\\S]{0,160}&::before[\\s\\S]{0,80}background:\\s*var\\(${token}\\)`))
  })

  it('paints the error label with error and the muted label with the muted text token', () => {
    expect(body()).toMatch(/\$tone == error[\s\S]{0,60}color:\s*var\(--error\)/)
    expect(body()).toMatch(/\$tone == muted[\s\S]{0,60}color:\s*var\(--login-text-muted\)/)
  })

  it('places the caption suffix 8 after the label', () => {
    expect(body()).toMatch(/var\(--text-caption\)/)
    expect(body()).toMatch(/(margin-left|gap|margin)\s*:\s*(8px|var\(--space-8\))/)
  })
})

describe('TC-25 slider mixins', () => {
  it('keeps the label on the left as 14 secondary text and the value on the right as mono 12 primary', () => {
    expect(sliderMixins).toMatch(/font-size:\s*(var\(--text-body-sm\)|14px)/)
    expect(sliderMixins).toMatch(/color:\s*var\(--login-text-secondary\)/)
    expect(sliderMixins).toMatch(/font-family:\s*var\(--font-mono\)/)
    expect(sliderMixins).toMatch(/font-size:\s*var\(--text-(mono|caption)\)/)
    expect(sliderMixins).toMatch(/color:\s*var\(--login-text-primary\)/)
  })

  it('keeps the label on the left and the value on the right', () => {
    expect(mixinBody('slider-header')).toMatch(/justify-content:\s*space-between/)
  })

  it('draws a 6 track and a 16 thumb', () => {
    expect(tokenValue('slider-track-height')).toBe('6px')
    expect(tokenValue('progress-height')).toBe('6px')
    expect(tokenValue('slider-thumb-size')).toBe('16px')
  })

  it('draws a 6 track on surface-active with the subtle ring', () => {
    expect(sliderMixins).toMatch(/height:\s*var\(--(progress|slider-track)-height\)/)
    expect(sliderMixins).toMatch(/background:\s*var\(--surface-active\)/)
    expect(sliderMixins).toMatch(/var\(--elevation-inset\)/)
  })

  it('fills with the solid accent, without a gradient', () => {
    const fill = mixinBody('slider-fill')
    expect(fill).toMatch(/background:\s*var\(--login-accent\)/)
    expect(fill).not.toMatch(/linear-gradient|accent-gradient/)
  })

  it('keeps a 16 thumb that grows to 1.15 with the hover ring', () => {
    expect(sliderMixins).toMatch(/var\(--slider-thumb-size\)/)
    expect(sliderMixins).toMatch(/scale\(1\.15\)/)
    expect(sliderMixins).toMatch(/var\(--login-accent-hover\)/)
  })

  it('rings the thumb with surface-card in the light theme', () => {
    expect(sliderMixins).toMatch(/:root\[data-theme\$=["']-light["']\]/)
    expect(sliderMixins).toMatch(/var\(--surface-card\)/)
  })

  it('keeps the light theme thumb ring before the hover ring', () => {
    const thumb = mixinBody('slider-thumb-core')
    const lightRing = thumb.search(/:root\[data-theme\$=["']-light["']\]/)
    const hoverRing = thumb.search(/:hover/)

    expect(lightRing).toBeGreaterThanOrEqual(0)
    expect(hoverRing).toBeGreaterThan(lightRing)
  })

  it('keeps the 32 gap between the label and the track', () => {
    expect(sliderMixins).toMatch(/var\(--space-32\)/)
  })

  it('fills the dual variant between low and frac', () => {
    const fill = mixinBody('slider-fill')
    expect(fill).toMatch(/&--dual[\s\S]{0,160}left:\s*var\(--slider-low\)/)
    expect(fill).toMatch(/&--dual[\s\S]{0,160}right:\s*calc\(100%\s*-\s*var\(--slider-frac\)\)/)
  })
})

describe('TC-43 slider focus ring', () => {
  it('shows the accent ring with the offset only on focus-visible', () => {
    expect(sliderMixins).toMatch(/:focus-visible/)
    expect(sliderMixins).toMatch(/var\(--focus-ring\)|2px solid var\(--accent-text\)/)
    expect(sliderMixins).toMatch(/var\(--focus-ring-offset\)/)
  })

  it('uses the 2 accent ring with a 2 offset', () => {
    expect(tokenValue('focus-ring')).toBe('2px solid var(--accent-text)')
    expect(tokenValue('focus-ring-offset')).toBe('2px')
  })

  it('rings the track on focus-visible', () => {
    expect(mixinBody('slider-track')).toMatch(/:focus-visible\s*\{[\s\S]{0,160}outline:\s*var\(--focus-ring\)[\s\S]{0,80}outline-offset:\s*var\(--focus-ring-offset\)/)
  })

  it('rings the thumb on focus-visible', () => {
    expect(mixinBody('slider-input')).toMatch(/:focus-visible\s*\{[\s\S]{0,320}::-webkit-slider-thumb\s*\{[\s\S]{0,80}outline:\s*var\(--focus-ring\)[\s\S]{0,80}outline-offset:\s*var\(--focus-ring-offset\)/)
  })

  it('grows and rings the thumb on hover', () => {
    expect(mixinBody('slider-thumb-core')).toMatch(/:hover\s*\{[\s\S]{0,120}scale\(1\.15\)[\s\S]{0,160}var\(--login-accent-hover\)/)
  })

  it('never rings the plain focus state left by a mouse click', () => {
    expect(sliderMixins.match(/:focus(?!-visible)/g) ?? []).toHaveLength(0)
  })
})

describe('existing mixin calls keep compiling', () => {
  it('accepts badge color, badge-count background and color and slider-header arguments', () => {
    expect(() => compile(`
      @use 'src/01-app/assets/mixins' as mixins;

      .badge-positional { @include mixins.badge(var(--accent-text)); }
      .badge-named { @include mixins.badge($color: var(--accent-text)); }
      .badge-count { @include mixins.badge-count($background: var(--accent-active-bg), $color: var(--accent-text)); }
      .slider-header { @include mixins.slider-header('speed-value', $header: false); }
    `)).not.toThrow()
  })

  it('accepts the plain includes and the new optional parameters', () => {
    expect(() => compile(`
      @use 'src/01-app/assets/mixins' as mixins;

      .badge { @include mixins.badge; }
      .badge-tones { @include mixins.badge($tone: success, $dot: true); }
      .badge-count { @include mixins.badge-count; }
      .badge-count-tones { @include mixins.badge-count($tone: fill); }
      .slider-header { @include mixins.slider-header; }
      .slider-track { @include mixins.slider-track; }
      .slider-fill { @include mixins.slider-fill; }
      .slider-thumb { @include mixins.slider-thumb-core; }
      .slider-input { @include mixins.slider-input; }
    `)).not.toThrow()
  })
})
