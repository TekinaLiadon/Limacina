export interface LogLineParts {
  time: string
  level: 'INFO' | 'WARN' | 'ERROR' | ''
  text: string
}

const TIME_SOURCE = '\\d{2}:\\d{2}:\\d{2}(?:\\.\\d{3})?'
const LAUNCHER_LINE = new RegExp(`^(?:\\[(${TIME_SOURCE})\\]|(${TIME_SOURCE}))\\s+(INFO|WARN|ERROR)(?:\\s+(.*))?$`)
const MINECRAFT_LINE = new RegExp(`^(?:\\[(${TIME_SOURCE})\\]|(${TIME_SOURCE}))\\s+\\[[^\\]]*\\/(INFO|WARN|ERROR)\\]:\\s*(.*)$`)

const toLevel = (value: string | undefined): LogLineParts['level'] => {
  if (value === 'INFO' || value === 'WARN' || value === 'ERROR') return value
  return ''
}

export function parseLogLine(line: string): LogLineParts {
  const launcher = LAUNCHER_LINE.exec(line)
  if (launcher !== null) {
    return {
      time: launcher[1] ?? launcher[2] ?? '',
      level: toLevel(launcher[3]),
      text: launcher[4] ?? '',
    }
  }

  const minecraft = MINECRAFT_LINE.exec(line)
  if (minecraft !== null) {
    return {
      time: minecraft[1] ?? minecraft[2] ?? '',
      level: toLevel(minecraft[3]),
      text: minecraft[4] ?? '',
    }
  }

  return { time: '', level: '', text: line }
}
