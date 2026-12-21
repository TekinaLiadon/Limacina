import DOMPurify from 'dompurify'
import { Marked, type Tokens } from 'marked'

function slugId(text: string): string {
  return text
    .toLowerCase()
    .trim()
    .replace(/[^\p{L}\p{N}\s_-]+/gu, '')
    .replace(/\s+/g, '-')
    .replace(/^-+|-+$/g, '')
}

function uniqueId(base: string, usedIds: Set<string>): string {
  let id = base
  let step = 0
  while (usedIds.has(id)) {
    step += 1
    id = `${base}-${step}`
  }
  usedIds.add(id)
  return id
}

export function renderMarkdown(source: string): string {
  const usedIds = new Set<string>()
  const markedInstance = new Marked({ async: false, gfm: true, breaks: true })
  markedInstance.use({
    renderer: {
      heading({ tokens, depth }: Tokens.Heading): string {
        const text = this.parser.parseInline(tokens)
        const plain = this.parser.parseInline(tokens, this.parser.textRenderer)
        const id = uniqueId(slugId(plain), usedIds)
        if (id === '') {
          return `<h${depth}>${text}</h${depth}>\n`
        }
        return `<h${depth} id="${id}">${text}</h${depth}>\n`
      },
    },
  })
  const html = markedInstance.parse(source, { async: false })
  return DOMPurify.sanitize(html, { USE_PROFILES: { html: true } })
}

export function resolveMarkdownUrl(href: string, baseUrl: string): string {
  try {
    return new URL(href, baseUrl).toString()
  } catch {
    return href
  }
}
