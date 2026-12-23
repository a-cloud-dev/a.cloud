import type { Node as PmNode } from 'prosemirror-model'
import type { Command, Plugin } from 'prosemirror-state'
import { prosemirrorToYXmlFragment, redoCommand, undoCommand, yCursorPlugin, ySyncPlugin, yUndoPlugin } from 'y-prosemirror'
import * as Y from 'yjs'
import type { Presence } from './presence'

const BODY = 'body'

export type CollabPlugins = { plugins: Plugin[]; undo: Command; redo: Command }

export function collabPlugins(doc: Y.Doc, presence: Presence): CollabPlugins {
  return {
    plugins: [ySyncPlugin(doc.getXmlFragment(BODY)), yCursorPlugin(presence.awareness), yUndoPlugin()],
    undo: undoCommand,
    redo: redoCommand,
  }
}

export function seedUpdate(content: PmNode): Uint8Array {
  const doc = new Y.Doc()
  prosemirrorToYXmlFragment(content, doc.getXmlFragment(BODY))
  return Y.encodeStateAsUpdate(doc)
}
