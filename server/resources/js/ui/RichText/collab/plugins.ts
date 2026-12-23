import type { Node as PmNode } from 'prosemirror-model'
import type { Plugin } from 'prosemirror-state'
import { prosemirrorToYXmlFragment, redoCommand, undoCommand, yCursorPlugin, ySyncPlugin, yUndoPlugin } from 'y-prosemirror'
import * as Y from 'yjs'
import type { History } from '../engine/keymap'
import type { Presence } from './presence'

const BODY = 'body'

export type CollabPlugins = { shared: Plugin[]; history: History }

export function collabPlugins(doc: Y.Doc, presence: Presence): CollabPlugins {
  return {
    shared: [ySyncPlugin(doc.getXmlFragment(BODY)), yCursorPlugin(presence.awareness)],
    history: { plugins: [yUndoPlugin()], undo: undoCommand, redo: redoCommand },
  }
}

export function seedUpdate(content: PmNode): Uint8Array {
  const doc = new Y.Doc()
  prosemirrorToYXmlFragment(content, doc.getXmlFragment(BODY))
  return Y.encodeStateAsUpdate(doc)
}
