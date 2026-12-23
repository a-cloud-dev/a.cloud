import type { EditorState } from 'prosemirror-state'

export type Trigger = { char: '/' | '@' | '#' | '[['; query: string }

const PATTERN = /(?:^|\s)(\[\[|[/@#])([\p{L}\p{N}._-]{0,30})$/u

export function triggerOf(state: EditorState): Trigger | null {
  const { $from, empty } = state.selection
  if (!empty || !$from.parent.isTextblock) return null
  const before = $from.parent.textBetween(0, $from.parentOffset, undefined, '￼')
  const match = PATTERN.exec(before)
  if (!match) return null
  const char = match[1]
  if (char !== '/' && char !== '@' && char !== '#' && char !== '[[') return null
  return { char, query: match[2] ?? '' }
}

export function triggerKey(state: EditorState): string {
  const trigger = triggerOf(state)
  return trigger ? `${trigger.char}${trigger.query}` : ''
}
