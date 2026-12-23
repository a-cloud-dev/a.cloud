import { Plugin, PluginKey, TextSelection, type EditorState } from 'prosemirror-state'
import { absolutePositionToRelativePosition, relativePositionToAbsolutePosition, ySyncPluginKey } from 'y-prosemirror'
import * as Y from 'yjs'

type Place = { anchor: Y.RelativePosition; head: Y.RelativePosition }

const key = new PluginKey('richOwnPlace')

function behindWhatIsLeft(state: EditorState, at: number): Y.RelativePosition | null {
  const sync = ySyncPluginKey.getState(state)
  if (!sync?.binding) return null
  const relative = absolutePositionToRelativePosition(at, sync.type, sync.binding.mapping)
  const found = Y.createAbsolutePositionFromRelativePosition(relative, sync.doc)
  return found && Y.createRelativePositionFromTypeIndex(found.type, found.index, -1)
}

export function keepOwnPlace(): Plugin {
  let place: Place | null = null
  return new Plugin({
    key,
    view: () => ({
      update: ({ state }) => {
        const anchor = behindWhatIsLeft(state, state.selection.anchor)
        const head = behindWhatIsLeft(state, state.selection.head)
        place = anchor && head ? { anchor, head } : null
      },
    }),
    appendTransaction: (transactions, _, state) => {
      if (!place || !transactions.some((tr) => tr.docChanged && tr.getMeta(ySyncPluginKey))) return null
      const sync = ySyncPluginKey.getState(state)
      if (!sync?.binding || !(state.selection instanceof TextSelection)) return null
      const [anchor, head] = [place.anchor, place.head].map((at) => relativePositionToAbsolutePosition(sync.doc, sync.type, at, sync.binding.mapping))
      if (typeof anchor !== 'number' || typeof head !== 'number') return null
      if (anchor === state.selection.anchor && head === state.selection.head) return null
      return state.tr.setSelection(TextSelection.between(state.doc.resolve(anchor), state.doc.resolve(head)))
    },
  })
}
