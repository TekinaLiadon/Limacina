import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  array,
  assert,
  boolean,
  constantFrom,
  oneof,
  property,
  record,
  string,
  stringMatching,
} from 'fast-check'
import { copyToClipboard, eventRect, getPathBaseName, joinPath, matchesExtension, randomId, stripAnsi, stripPathSuffix } from '../utils'

const PATH_SEGMENT = stringMatching(/^[A-Za-z0-9_-]{1,8}$/)
const PARENT_PATH = oneof(
  record({
    windows: boolean(),
    segments: array(PATH_SEGMENT, { minLength: 1, maxLength: 4 }),
  }).map(({ windows, segments }) =>
    windows ? `C:\\${segments.join('\\')}` : `/${segments.join('/')}`,
  ),
  constantFrom('C:', 'C:\\'),
)
const windowsSeparator = (parent: string): string =>
  parent.includes('\\') || /^[A-Za-z]:/.test(parent) ? '\\' : '/'
const driveRoot = (parent: string): string => (/^[A-Za-z]:$/.test(parent) ? `${parent}\\` : parent)
const CHILD_NAME = stringMatching(/^[A-Za-z0-9_.+() -]{1,10}$/).filter(
  (name) => name !== '.' && name !== '..',
)
const RAW_CHILD = oneof(
  string({ maxLength: 24 }),
  record({
    windows: boolean(),
    segments: array(
      oneof(constantFrom('..', '.', 'sub', 'file', ''), string({ maxLength: 4 })),
      { minLength: 1, maxLength: 6 },
    ),
  }).map(({ windows, segments }) => segments.join(windows ? '\\' : '/')),
  constantFrom('../escape', '..', 'a/../../b', '\\..\\..\\x'),
)

describe('joinPath', () => {
  it('joins with the forward separator for a posix parent', () => {
    expect(joinPath('/home/user', 'java')).toBe('/home/user/java')
  })

  it('joins with the backslash separator for a windows parent', () => {
    expect(joinPath('C:\\Games', 'bin')).toBe('C:\\Games\\bin')
  })

  it('trims trailing separators from the parent', () => {
    expect(joinPath('/home/user/', 'java')).toBe('/home/user/java')
    expect(joinPath('/home/user//', 'java')).toBe('/home/user/java')
    expect(joinPath('C:\\Games\\', 'bin')).toBe('C:\\Games\\bin')
  })
})

describe('stripPathSuffix', () => {
  it('strips a posix suffix', () => {
    expect(stripPathSuffix('/home/user/java', 'java')).toBe('/home/user')
  })

  it('strips a windows suffix', () => {
    expect(stripPathSuffix('C:\\Games\\java', 'java')).toBe('C:\\Games')
  })

  it('escapes regex special characters in the suffix', () => {
    expect(stripPathSuffix('/opt/java-21+ (x64)', 'java-21+ (x64)')).toBe('/opt')
  })

  it('keeps the path when the suffix is not at the end', () => {
    expect(stripPathSuffix('/home/user/java/bin', 'java')).toBe('/home/user/java/bin')
  })
})

describe('TC-1: корень диска Windows переживает stripPathSuffix и joinPath', () => {
  it('stripPathSuffix(C:\\Games, Games) возвращает C:\\ с разделителем', () => {
    expect(stripPathSuffix('C:\\Games', 'Games')).toBe('C:\\')
  })

  it('roundtrip stripPathSuffix и joinPath возвращает C:\\Games', () => {
    expect(joinPath(stripPathSuffix('C:\\Games', 'Games'), 'Games')).toBe('C:\\Games')
  })

  it('joinPath(C:\\, Limacina) и joinPath(C:, Limacina) возвращают C:\\Limacina', () => {
    expect(joinPath('C:\\', 'Limacina')).toBe('C:\\Limacina')
    expect(joinPath('C:', 'Limacina')).toBe('C:\\Limacina')
  })
})

describe('TC-2: POSIX-корень при снятии последнего сегмента сохраняет разделитель', () => {
  it('stripPathSuffix(/Limacina, Limacina) возвращает / вместо пустой строки', () => {
    expect(stripPathSuffix('/Limacina', 'Limacina')).toBe('/')
  })
})

describe('joinPath и stripPathSuffix: свойства', () => {
  it('round-trip сохраняет родителя для безопасного имени', () => {
    assert(
      property(PARENT_PATH, CHILD_NAME, (parent, child) => {
        const joined = joinPath(parent, child)
        const separator = windowsSeparator(parent)
        const trimmed = parent.replace(/[\\/]+$/, '')
        expect(joined).toBe(`${trimmed}${separator}${child}`)
        expect(joined.startsWith(parent)).toBe(true)
        expect(stripPathSuffix(joined, child)).toBe(driveRoot(parent))
      }),
      { numRuns: 100 },
    )
  })

  it('произвольный child не выводит путь за пределы родителя', () => {
    assert(
      property(PARENT_PATH, RAW_CHILD, (parent, child) => {
        const joined = joinPath(parent, child)
        const separator = windowsSeparator(parent)
        const parentSegments = parent.split(separator).filter((segment) => segment !== '')
        const joinedSegments = joined.split(separator).filter((segment) => segment !== '')
        expect(joinedSegments.slice(0, parentSegments.length)).toEqual(parentSegments)
        const tail = joinedSegments.slice(parentSegments.length)
        expect(tail).not.toContain('..')
        expect(tail).not.toContain('.')
      }),
      { numRuns: 100 },
    )
  })
})

describe('getPathBaseName', () => {
  it('returns the last segment for posix and windows paths', () => {
    expect(getPathBaseName('/models/hero.cpmproject')).toBe('hero.cpmproject')
    expect(getPathBaseName('C:\\Models\\hero.cpmproject')).toBe('hero.cpmproject')
  })

  it('returns a bare name unchanged', () => {
    expect(getPathBaseName('hero.cpmproject')).toBe('hero.cpmproject')
  })
})

describe('matchesExtension', () => {
  it('matches a plain extension token regardless of the file name case', () => {
    expect(matchesExtension('Hero.PNG', ['png', 'cpmproject'])).toBe(true)
    expect(matchesExtension('model.cpmproject', ['png', 'cpmproject'])).toBe(true)
  })

  it('matches dotted extension tokens from a comma-joined accept string', () => {
    expect(matchesExtension('skin.png', '.png,image/png'.split(','))).toBe(true)
    expect(matchesExtension('skin.jpg', '.png,image/png'.split(','))).toBe(false)
  })

  it('normalizes token case and surrounding spaces', () => {
    expect(matchesExtension('skin.png', ['.PNG', ' jpg '])).toBe(true)
    expect(matchesExtension('skin.jpg', ['.PNG', ' jpg '])).toBe(true)
    expect(matchesExtension('skin.txt', ['.PNG', ' jpg '])).toBe(false)
  })

  it('never matches a mime token against the file extension', () => {
    expect(matchesExtension('skin.png', ['image/png'])).toBe(false)
  })

  it('rejects names without a matching extension', () => {
    expect(matchesExtension('archive.zip', ['png'])).toBe(false)
    expect(matchesExtension('README', ['png'])).toBe(false)
  })

  it('matches multi-part extension tokens and the exact default file name', () => {
    expect(matchesExtension('pack.limmods.json', ['.limmods.json'])).toBe(true)
    expect(matchesExtension('limmods.json', ['.limmods.json'])).toBe(true)
    expect(matchesExtension('skin.png', ['.png'])).toBe(true)
    expect(matchesExtension('mods.txt', ['.limmods.json'])).toBe(false)
  })
})

describe('randomId', () => {
  it('generates unique prefixed ids', () => {
    const first = randomId()
    const second = randomId()
    expect(first).toMatch(/^re-/)
    expect(first).not.toBe(second)
  })
})

describe('eventRect', () => {
  const rect = {
    x: 10,
    y: 20,
    width: 120,
    height: 32,
    top: 20,
    right: 130,
    bottom: 52,
    left: 10,
    toJSON: (): Record<string, never> => ({}),
  } as DOMRect

  it('returns the rect of the element that owns the handler', () => {
    const button = document.createElement('button')
    vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(rect)
    document.body.appendChild(button)
    let result: DOMRect | null = null
    button.addEventListener('click', (event: Event): void => {
      result = eventRect(event)
    })

    button.click()

    expect(result).toBe(rect)
    button.remove()
  })

  it('returns null without an element current target', () => {
    const event = { currentTarget: null } as unknown as Event
    expect(eventRect(event)).toBeNull()
    expect(eventRect({ currentTarget: document } as unknown as Event)).toBeNull()
  })
})

describe('stripAnsi', () => {
  it('strips SGR color codes and keeps the visible text', () => {
    expect(stripAnsi('\x1B[m\x1B[33m[11:14:32.259] [main/WARN]\x1B[0m')).toBe('[11:14:32.259] [main/WARN]')
  })

  it('strips OSC sequences and control characters while keeping line breaks and tabs', () => {
    expect(stripAnsi('\x1B]0;title\x07\x1B[31mпервая строка\x1B[0m\n\tвторая строка\x08')).toBe('первая строка\n\tвторая строка')
  })

  it('keeps plain multiline error text unchanged', () => {
    const text = 'Не удалось запустить игру: игра завершилась\n[11:14:32] Reference map could not be read'
    expect(stripAnsi(text)).toBe(text)
  })
})

describe('copyToClipboard', () => {
  const writeText = vi.fn<(text: string) => Promise<void>>()

  beforeEach(() => {
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText },
      configurable: true,
    })
  })

  afterEach(() => {
    writeText.mockReset()
  })

  it('writes text to the clipboard', async () => {
    writeText.mockResolvedValue(undefined)
    await copyToClipboard('hello')
    expect(writeText).toHaveBeenCalledWith('hello')
  })

  it('propagates clipboard failures', async () => {
    writeText.mockRejectedValue(new Error('denied'))
    await expect(copyToClipboard('hello')).rejects.toThrow('denied')
  })
})
