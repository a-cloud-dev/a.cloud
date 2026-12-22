import { undoDepth, redoDepth } from 'prosemirror-history'
import type { EditorState } from 'prosemirror-state'
import { currentStyle, type NamedStyle } from '../commands/styles'
import { listKindOf, type ListKind } from '../commands/lists'
import { markActive } from '../commands/marks'
import { selectionBlocks } from '../commands/paragraph'
import { asList } from '../schema/attrGuards'
import type { StyleResolver } from '../schema/styles'
import { tableAt } from '../table/tableOps'

export type ToolbarState = {
  bold: boolean
  italic: boolean
  underline: boolean
  strike: boolean
  link: string | null
  style: NamedStyle
  list: ListKind | null
  canUndo: boolean
  canRedo: boolean
  hasSelection: boolean
  inTable: boolean
}

function linkAt(state: EditorState): string | null {
  const type = state.schema.marks.link
  if (!type) return null
  const { $from, from, to, empty } = state.selection
  const mark = empty ? type.isInSet($from.marks()) : state.doc.rangeHasMark(from, to, type) ? state.doc.resolve(from + 1).marks().find((candidate) => candidate.type === type) : undefined
  return typeof mark?.attrs.href === 'string' ? mark.attrs.href : null
}

export function computeToolbarState(state: EditorState, resolver: StyleResolver): ToolbarState {
  const marks = state.schema.marks
  const active = (name: string) => (marks[name] ? markActive(state, marks[name]) : false)
  const first = selectionBlocks(state)[0]
  const style = currentStyle(state)
  const base = resolver.resolve(first && typeof first.attrs.styleId === 'string' ? first.attrs.styleId : null, style.level)
  return {
    bold: active('bold') || base.run.bold === true,
    italic: active('italic') || base.run.italic === true,
    underline: active('underline'),
    strike: active('strike'),
    link: linkAt(state),
    style,
    list: listKindOf(first ? asList(first.attrs.list) : null),
    canUndo: undoDepth(state) > 0,
    canRedo: redoDepth(state) > 0,
    hasSelection: !state.selection.empty,
    inTable: tableAt(state) !== null,
  }
}

export function sameToolbar(a: ToolbarState, b: ToolbarState): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}
