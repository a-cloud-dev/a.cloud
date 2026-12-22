import { InputRule, inputRules } from 'prosemirror-inputrules'
import type { EditorState, Plugin, Transaction } from 'prosemirror-state'
import { asList } from '../schema/attrGuards'
import { listKindOf } from '../commands/lists'
import type { ListAttrs } from '../model/wire'

const bullet: ListAttrs = { numId: null, level: 0, kind: 'bullet', format: 'bullet', text: '•' }
const ordered: ListAttrs = { numId: null, level: 0, kind: 'ordered', format: 'decimal', text: '%1.' }
const task: ListAttrs = { numId: null, level: 0, kind: 'bullet', format: 'bullet', text: '☐' }

function retyped(state: EditorState, start: number, end: number, name: string, attrs: Record<string, unknown>): Transaction | null {
  const { $from } = state.selection
  const type = state.schema.nodes[name]
  if (!type || $from.parent.type.name !== 'paragraph' || start !== $from.start()) return null
  if (!$from.node(-1).canReplaceWith($from.index(-1), $from.indexAfter(-1), type)) return null
  const tr = state.tr.delete(start, end)
  return tr.setNodeMarkup(tr.mapping.map($from.before()), type, attrs)
}

function listRule(pattern: RegExp, list: ListAttrs): InputRule {
  return new InputRule(pattern, (state, _match, start, end) => {
    const { parent } = state.selection.$from
    const kind = listKindOf(asList(parent.attrs.list))
    if (kind !== null && !(list === task && kind === 'bullet')) return null
    return retyped(state, start, end, 'paragraph', { ...parent.attrs, list })
  })
}

const headingRule = new InputRule(/^(#{1,3})\s$/, (state, match, start, end) => {
  const { parent } = state.selection.$from
  const level = match[1]?.length ?? 1
  if (asList(parent.attrs.list)) return null
  return retyped(state, start, end, 'heading', { ...parent.attrs, styleId: `Heading${level}`, level, spacing: null })
})

const codeRule = new InputRule(/^```$/, (state, _match, start, end) => {
  const { parent } = state.selection.$from
  if (asList(parent.attrs.list) || parent.content.size !== end - start) return null
  return retyped(state, start, end, 'codeBlock', { id: parent.attrs.id })
})

function markRule(pattern: RegExp, sign: string, name: string): InputRule {
  return new InputRule(pattern, (state, match, start, end) => {
    const type = state.schema.marks[name]
    const words = match[1]
    if (!type || !words) return null
    const tr = state.tr.delete(start + sign.length + words.length, end).delete(start, start + sign.length)
    return tr.addMark(start, start + words.length, type.create()).removeStoredMark(type)
  })
}

export function typingRules(): Plugin {
  return inputRules({
    rules: [
      listRule(/^\s*([-*•])\s$/, bullet),
      listRule(/^\s*(\d+)[.)]\s$/, ordered),
      listRule(/^\[\s?\]\s$/, task),
      headingRule,
      codeRule,
      markRule(/(?<![*\p{L}\p{N}])\*\*([^*\s](?:[^*]*[^*\s])?)\*\*$/u, '**', 'bold'),
      markRule(/(?<![*\p{L}\p{N}])\*([^*\s](?:[^*]*[^*\s])?)\*$/u, '*', 'italic'),
    ],
  })
}
