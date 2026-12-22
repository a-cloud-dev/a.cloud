import type { Schema } from 'prosemirror-model'
import type { DocMark, DocNode, JsonValue } from './wire'

type Bag = { [key: string]: JsonValue }

const isBag = (value: unknown): value is Bag => typeof value === 'object' && value !== null && !Array.isArray(value)

function known(schema: Schema, kind: 'nodes' | 'marks', type: unknown): ReadonlySet<string> {
  const spec = typeof type === 'string' ? schema[kind][type]?.spec.attrs : undefined
  return new Set(spec ? Object.keys(spec) : [])
}

function liftAttrs(schema: Schema, kind: 'nodes' | 'marks', type: string, attrs: Bag | undefined): Bag | undefined {
  if (!attrs) return attrs
  const names = known(schema, kind, type)
  const lifted: Bag = {}
  const kept: Bag = {}
  for (const [key, value] of Object.entries(attrs)) {
    if (names.has(key) && key !== 'kept') lifted[key] = value
    else kept[key] = value
  }
  return Object.keys(kept).length > 0 ? { ...lifted, kept } : lifted
}

function liftMark(schema: Schema, mark: DocMark): DocMark {
  const attrs = liftAttrs(schema, 'marks', mark.type, mark.attrs)
  return attrs ? { ...mark, attrs } : mark
}

export function liftUnknown(schema: Schema, node: DocNode): DocNode {
  const out: DocNode = { ...node }
  const attrs = node.type === 'text' ? node.attrs : liftAttrs(schema, 'nodes', node.type, node.attrs)
  if (attrs) out.attrs = attrs
  if (node.marks) out.marks = node.marks.map((mark) => liftMark(schema, mark))
  if (node.content) out.content = node.content.map((child) => liftUnknown(schema, child))
  return out
}

function restoreAttrs(attrs: Bag | undefined): Bag | undefined {
  if (!attrs) return undefined
  const { kept, ...own } = attrs
  const merged: Bag = { ...(isBag(kept) ? kept : {}), ...own }
  return Object.keys(merged).length > 0 ? merged : undefined
}

function restoreMark(mark: DocMark): DocMark {
  const attrs = restoreAttrs(mark.attrs)
  return attrs ? { type: mark.type, attrs } : { type: mark.type }
}

export function restoreKept(node: DocNode): DocNode {
  const out: DocNode = { ...node }
  const attrs = restoreAttrs(node.attrs)
  if (attrs) out.attrs = attrs
  else delete out.attrs
  if (node.marks) out.marks = node.marks.map(restoreMark)
  if (node.content) out.content = node.content.map(restoreKept)
  return out
}
