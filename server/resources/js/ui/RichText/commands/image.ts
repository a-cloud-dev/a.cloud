import { NodeSelection, type Command } from 'prosemirror-state'
import { newId } from '../schema/units'

export function insertImageBlock(src: string, width: number, height: number, alt: string | null): Command {
  return (state, dispatch) => {
    const { image, paragraph } = state.schema.nodes
    if (!image || !paragraph) return false
    const { $from } = state.selection
    const picture = image.create({ src, width, height, alt, id: newId() })
    if (dispatch) {
      const emptyBlock = $from.parent.isTextblock && $from.parent.content.size === 0
      if (emptyBlock) dispatch(state.tr.replaceSelectionWith(picture).scrollIntoView())
      else {
        const at = $from.after($from.depth)
        const tr = state.tr.insert(at, paragraph.create({ id: newId() }, picture))
        dispatch(tr.setSelection(NodeSelection.create(tr.doc, at + 1)).scrollIntoView())
      }
    }
    return true
  }
}
