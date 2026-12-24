import * as Y from 'yjs'
import type { CollabMessage } from './room'
import { fromText, Pieces } from './wire'

export const epochOf = (doc: Y.Doc): unknown => doc.getMap('meta').get('epoch')

export function epochIn({ snapshot, ops }: Extract<CollabMessage, { t: 'joined' }>): unknown {
  const incoming = new Y.Doc()
  const pieces = new Pieces()
  if (snapshot?.data) Y.applyUpdate(incoming, fromText(snapshot.data))
  ops.map((op) => pieces.take(op.data)).forEach((update) => update && Y.applyUpdate(incoming, update))
  return epochOf(incoming)
}

export function startOf(seed: Uint8Array, epoch: string): Uint8Array {
  const first = new Y.Doc()
  first.getMap('meta').set('epoch', epoch)
  Y.applyUpdate(first, seed)
  return Y.encodeStateAsUpdate(first)
}
