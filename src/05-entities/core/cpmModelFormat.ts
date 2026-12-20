import type { ModelFormat, UserContentItem } from '@/06-shared'

export function modelFormatOf(item: UserContentItem): ModelFormat {
  return item.format ?? 'cpm'
}

export function filterByFormat(items: UserContentItem[], format: ModelFormat): UserContentItem[] {
  return items.filter((item) => modelFormatOf(item) === format)
}
