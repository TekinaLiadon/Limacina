import { array, assert, constantFrom, integer, property, string, tuple } from 'fast-check'
import { describe, expect, it } from 'vitest'
import { parseLogLine, type LogLineParts } from '../parseLogLine'

const LEVELS = ['INFO', 'WARN', 'ERROR'] as const

const pad2 = (value: number): string => String(value).padStart(2, '0')

const pad3 = (value: number): string => String(value).padStart(3, '0')

const fullTimeArbitrary = tuple(
  integer({ min: 0, max: 23 }),
  integer({ min: 0, max: 59 }),
  integer({ min: 0, max: 59 }),
  integer({ min: 0, max: 999 }),
).map(([hours, minutes, seconds, millis]) => `${pad2(hours)}:${pad2(minutes)}:${pad2(seconds)}.${pad3(millis)}`)

const shortTimeArbitrary = tuple(
  integer({ min: 0, max: 23 }),
  integer({ min: 0, max: 59 }),
  integer({ min: 0, max: 59 }),
).map(([hours, minutes, seconds]) => `${pad2(hours)}:${pad2(minutes)}:${pad2(seconds)}`)

const levelArbitrary = constantFrom(...LEVELS)

const messageArbitrary = array(
  constantFrom('a', 'b', 'c', 'Я', 'ж', '0', '1', ' ', '-', '.', ':', '[', ']'),
  { minLength: 1, maxLength: 40 },
)
  .map((chars) => chars.join('').trim())
  .filter((message) => message.length > 0)

const expectedParts = (time: string, level: LogLineParts['level'], text: string): LogLineParts => ({
  time,
  level,
  text,
})

describe('parseLogLine', () => {
  it('TC-5: splits a launcher line into time, level and text', () => {
    expect(parseLogLine('12:41:06.018 ERROR [sync.download] хеш не совпал')).toEqual(
      expectedParts('12:41:06.018', 'ERROR', '[sync.download] хеш не совпал'),
    )
  })

  it('TC-5: splits a Minecraft line with brackets and a thread wrapper', () => {
    expect(parseLogLine('[15:55:17] [Worker-Main-12/WARN]: Worker-Main-12 died')).toEqual(
      expectedParts('15:55:17', 'WARN', 'Worker-Main-12 died'),
    )
  })

  it('TC-5: returns empty time and level and the full source line when there is nothing to parse', () => {
    const line = 'launcher line without time and level'

    expect(parseLogLine(line)).toEqual(expectedParts('', '', line))
    expect(parseLogLine('[main] started')).toEqual(expectedParts('', '', '[main] started'))
    expect(parseLogLine('')).toEqual(expectedParts('', '', ''))
  })

  it('recognizes INFO and ERROR and a time without milliseconds', () => {
    expect(parseLogLine('12:41:02.114 INFO [launch.config] профиль Cordelia')).toEqual(
      expectedParts('12:41:02.114', 'INFO', '[launch.config] профиль Cordelia'),
    )
    expect(parseLogLine('12:41:06 ERROR [sync.download] хеш не совпал')).toEqual(
      expectedParts('12:41:06', 'ERROR', '[sync.download] хеш не совпал'),
    )
    expect(parseLogLine('[15:55:17] [main/INFO]: Sound engine started')).toEqual(
      expectedParts('15:55:17', 'INFO', 'Sound engine started'),
    )
    expect(parseLogLine('[15:55:17] [Worker-Main-12/ERROR]: chunk failed')).toEqual(
      expectedParts('15:55:17', 'ERROR', 'chunk failed'),
    )
  })

  it('keeps the whole Minecraft message after the separator including colons', () => {
    expect(parseLogLine('[15:55:17] [Worker-Main-12/WARN]: a: b c')).toEqual(
      expectedParts('15:55:17', 'WARN', 'a: b c'),
    )
  })

  it('returns empty time and level when either part is missing or the level is unknown', () => {
    const lines = [
      '12:41:06.018 [sync.download] хеш не совпал',
      'ERROR [sync.download] хеш не совпал',
      '12:41:06.018 DEBUG [sync.download] хеш не совпал',
      '12:41:06.018 [sync.download] ERROR внутри текста',
      '[15:55:17] [Worker-Main-12/DEBUG]: сообщение',
    ]

    for (const line of lines) {
      expect(parseLogLine(line), line).toEqual(expectedParts('', '', line))
    }
  })

  it('property: recognized launcher lines recombine into the source line without loss', () => {
    const standardArbitrary = tuple(fullTimeArbitrary, levelArbitrary, messageArbitrary)

    assert(
      property(standardArbitrary, ([time, level, message]) => {
        const line = `${time} ${level} ${message}`
        const parts = parseLogLine(line)

        expect(parts).toEqual(expectedParts(time, level, message))
        expect(`${parts.time} ${parts.level} ${parts.text}`).toBe(line)
      }),
      { numRuns: 150 },
    )
  })

  it('property: recognized Minecraft lines keep time, level and message without loss', () => {
    const minecraftArbitrary = tuple(shortTimeArbitrary, levelArbitrary, messageArbitrary)

    assert(
      property(minecraftArbitrary, ([time, level, message]) => {
        const line = `[${time}] [Worker-Main-12/${level}]: ${message}`
        const parts = parseLogLine(line)

        expect(parts).toEqual(expectedParts(time, level, message))
        expect(`${parts.time} ${parts.level} ${parts.text}`).toBe(`${time} ${level} ${message}`)
      }),
      { numRuns: 150 },
    )
  })

  it('property: an unrecognized line is returned whole and parseLogLine stays pure', () => {
    assert(
      property(string({ maxLength: 80 }), (line) => {
        const parts = parseLogLine(line)
        const repeated = parseLogLine(line)

        expect(repeated).toEqual(parts)
        if (parts.time === '' || parts.level === '') {
          expect(parts.time).toBe('')
          expect(parts.level).toBe('')
          expect(parts.text).toBe(line)
          return
        }
        expect(line).toContain(parts.time)
        expect(line).toContain(parts.level)
        expect(line).toContain(parts.text)
      }),
      { numRuns: 150 },
    )
  })
})
