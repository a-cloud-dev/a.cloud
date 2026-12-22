import type { NodeType } from 'prosemirror-model'
import type { Command, EditorState } from 'prosemirror-state'
import type { StyleResolver } from '../schema/styles'
import { selectionBlocks } from './paragraph'

export type NamedStyle = { id: string; level: number | null }

export const NORMAL: NamedStyle = { id: 'Normal', level: null }
export const HEADING_1: NamedStyle = { id: 'Heading1', level: 1 }
export const HEADING_2: NamedStyle = { id: 'Heading2', level: 2 }
export const HEADING_3: NamedStyle = { id: 'Heading3', level: 3 }

export const TEXT_STYLES: readonly NamedStyle[] = [NORMAL, HEADING_1, HEADING_2, HEADING_3]

function typeFor(state: EditorState, level: number | null): NodeType | undefined {
  return level === null ? state.schema.nodes.paragraph : state.schema.nodes.heading
}

export function setStyle(style: NamedStyle, resolver: StyleResolver): Command {
  return (state, dispatch) => {
    const known = resolver.styleNamed(style.id)
    const styleId = known?.id ?? style.id
    const tr = state.tr
    let changed = false
    const { from, to } = state.selection
    state.doc.nodesBetween(from, to, (node, pos) => {
      if (node.type.name !== 'paragraph' && node.type.name !== 'heading') return true
      const type = typeFor(state, style.level)
      if (!type) return false
      tr.setNodeMarkup(pos, type, { ...node.attrs, styleId: style.id === 'Normal' ? null : styleId, level: style.level ?? 1, spacing: null })
      changed = true
      return false
    })
    if (changed && dispatch) dispatch(tr.scrollIntoView())
    return changed
  }
}

export function currentStyle(state: EditorState): NamedStyle {
  const first = selectionBlocks(state)[0]
  if (!first) return { id: 'Normal', level: null }
  if (first.type.name === 'heading') return { id: typeof first.attrs.styleId === 'string' ? first.attrs.styleId : `Heading${first.attrs.level}`, level: Number(first.attrs.level) || 1 }
  return { id: typeof first.attrs.styleId === 'string' ? first.attrs.styleId : 'Normal', level: null }
}
