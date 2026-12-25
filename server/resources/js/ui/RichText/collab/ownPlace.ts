import { Plugin, PluginKey, TextSelection, type EditorState } from 'prosemirror-state'
import { absolutePositionToRelativePosition, relativePositionToAbsolutePosition, ySyncPluginKey } from 'y-prosemirror'
import * as Y from 'yjs'

export type Place = { anchor: Y.RelativePosition; head: Y.RelativePosition }

const key = new PluginKey('richOwnPlace')

function behindWhatIsLeft(state: EditorState, at: number): Y.RelativePosition | null {
  const sync = ySyncPluginKey.getState(state)
  if (!sync?.binding) return null
  const relative = absolutePositionToRelativePosition(at, sync.type, sync.binding.mapping)
  const found = Y.createAbsolutePositionFromRelativePosition(relative, sync.doc)
  return found && Y.createRelativePositionFromTypeIndex(found.type, found.index, -1)
}

export function placeIn(state: EditorState): Place | null {
  const anchor = behindWhatIsLeft(state, state.selection.anchor)
  const head = behindWhatIsLeft(state, state.selection.head)
  return anchor && head ? { anchor, head } : null
}

export function keepOwnPlace(before: Place | null): Plugin {
  let place = before
  let isBack = before === null
  return new Plugin({
    key,
    view: () => ({
      update: ({ state }) => {
        if (isBack) place = placeIn(state)
      },
    }),
    appendTransaction: (transactions, _, state) => {
      if (!place || !transactions.some((tr) => tr.docChanged && tr.getMeta(ySyncPluginKey))) return null
      const sync = ySyncPluginKey.getState(state)
      if (!sync?.binding || !(state.selection instanceof TextSelection)) return null
      const [anchor, head] = [place.anchor, place.head].map((at) => relativePositionToAbsolutePosition(sync.doc, sync.type, at, sync.binding.mapping))
      const isReturning = !isBack
      isBack = true
      if (typeof anchor !== 'number' || typeof head !== 'number') return null
      if (anchor === state.selection.anchor && head === state.selection.head) return null
      const tr = state.tr.setSelection(TextSelection.between(state.doc.resolve(anchor), state.doc.resolve(head)))
      return isReturning ? tr.scrollIntoView() : tr
    },
  })
}
