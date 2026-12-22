import type { Command } from 'prosemirror-state'
import { eachTextBlock } from './paragraph'

export const clearFormatting: Command = (state, dispatch) => {
  const { from, to, empty, $from } = state.selection
  const tr = state.tr
  if (empty) {
    tr.setStoredMarks([])
  } else {
    for (const type of Object.values(state.schema.marks)) {
      if (type.name === 'comment' || type.name === 'insertion' || type.name === 'deletion' || type.name === 'opaqueMark') continue
      tr.removeMark(from, to, type)
    }
  }
  eachTextBlock(state, (node, pos) => {
    const keep = { id: node.attrs.id, list: node.attrs.list, level: node.attrs.level }
    const type = node.type.name === 'heading' ? state.schema.nodes.paragraph : node.type
    if (type) tr.setNodeMarkup(pos, type, { ...keep })
  })
  if (dispatch) dispatch(tr.scrollIntoView())
  return $from !== undefined
}
