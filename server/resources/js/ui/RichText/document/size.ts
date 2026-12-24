import type { Node as PmNode } from 'prosemirror-model'
import { DOCUMENT_BYTES } from '@a-cloud/ui/protocol'
import { serializeNode } from '../model/serialize'
import type { DocNode } from '../model/wire'
import { findIdFixes } from '../plugins/uniqueIds'

const NEARLY_FULL = 0.9
const NAME_BYTES = 48

const encoder = new TextEncoder()

export const bytesIn = (value: DocNode | null): number => encoder.encode(JSON.stringify(value)).length

export const isTooLong = (value: DocNode | null): boolean => bytesIn(value) > DOCUMENT_BYTES

export type Measure = (doc: PmNode) => number

export function createMeasure(judged: (value: DocNode) => DocNode = (value) => value): Measure {
  const known = new WeakMap<PmNode, number>()
  return (doc) => {
    const found = known.get(doc)
    if (found !== undefined) return found
    const bytes = bytesIn(judged(serializeNode(doc))) + findIdFixes(doc, () => '').length * NAME_BYTES
    known.set(doc, bytes)
    return bytes
  }
}

export function excessOf(bytes: number): number | null {
  if (bytes > DOCUMENT_BYTES) return bytes - DOCUMENT_BYTES
  return bytes >= DOCUMENT_BYTES * NEARLY_FULL ? 0 : null
}
