import { toggleMark } from 'prosemirror-commands'
import type { MarkType } from 'prosemirror-model'
import type { Command, EditorState } from 'prosemirror-state'

export function markActive(state: EditorState, type: MarkType): boolean {
  const { from, $from, to, empty } = state.selection
  if (empty) return Boolean(type.isInSet(state.storedMarks ?? $from.marks()))
  return state.doc.rangeHasMark(from, to, type)
}

export function toggle(name: string): Command {
  return (state, dispatch, view) => {
    const type = state.schema.marks[name]
    return type ? toggleMark(type)(state, dispatch, view) : false
  }
}

export function setLink(href: string | null, title: string | null = null): Command {
  return (state, dispatch) => {
    const type = state.schema.marks.link
    if (!type) return false
    const { from, to, empty } = state.selection
    if (empty && href === null) return false
    if (dispatch) {
      const tr = state.tr
      if (empty && href !== null) {
        tr.insertText(href, from).addMark(from, from + href.length, type.create({ href, title }))
      } else if (href === null) tr.removeMark(from, to, type)
      else tr.addMark(from, to, type.create({ href, title }))
      dispatch(tr.scrollIntoView())
    }
    return true
  }
}
