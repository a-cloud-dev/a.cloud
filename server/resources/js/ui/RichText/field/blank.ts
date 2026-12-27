import type { DocNode } from '../model/wire'

const SHOWS_NOTHING_ITSELF: ReadonlySet<string> = new Set(['doc', 'paragraph', 'heading', 'hardBreak', 'tab'])

export function isBlank({ type, text = '', content = [] }: DocNode): boolean {
  if (type === 'text') return text.trim() === ''
  return SHOWS_NOTHING_ITSELF.has(type) && content.every(isBlank)
}
