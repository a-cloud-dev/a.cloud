import type { Node as PmNode, Schema } from 'prosemirror-model'
import { prosemirrorToYXmlFragment, redoCommand, undoCommand, yCursorPlugin, ySyncPlugin, ySyncPluginKey, yUndoPlugin, yXmlFragmentToProseMirrorRootNode } from 'y-prosemirror'
import * as Y from 'yjs'
import { keepOwnPlace, type Place } from './ownPlace'
import type { Presence } from './presence'
import type { SharedEditing } from './shared'

const BODY = 'body'

export function collabPlugins(doc: Y.Doc, presence: Presence, before: Place | null = null): SharedEditing {
  return {
    plugins: [ySyncPlugin(doc.getXmlFragment(BODY)), yCursorPlugin(presence.awareness), keepOwnPlace(before)],
    history: { plugins: [yUndoPlugin()], undo: undoCommand, redo: redoCommand },
    isFromOthers: (tr) => Boolean(tr.getMeta(ySyncPluginKey)),
  }
}

export function seedUpdate(content: PmNode): Uint8Array {
  const doc = new Y.Doc()
  prosemirrorToYXmlFragment(content, doc.getXmlFragment(BODY))
  return Y.encodeStateAsUpdate(doc)
}

export function contentOf(shared: Y.Doc, schema: Schema): PmNode {
  const copy = new Y.Doc()
  Y.applyUpdate(copy, Y.encodeStateAsUpdate(shared))
  return yXmlFragmentToProseMirrorRootNode(copy.getXmlFragment(BODY), schema)
}
