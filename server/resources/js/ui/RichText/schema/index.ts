import { Schema, type MarkSpec, type NodeSpec } from 'prosemirror-model'
import { MARKS } from './marks'
import { buildNodes, type MediaUrl } from './nodes'

const KEPT = { default: null } as const

function withKept<Spec extends NodeSpec | MarkSpec>(specs: Record<string, Spec>): Record<string, Spec> {
  return Object.fromEntries(Object.entries(specs).map(([name, spec]) => [name, { ...spec, attrs: { ...spec.attrs, kept: KEPT } }]))
}

export function createSchema(media: MediaUrl, extensions: Record<string, NodeSpec> = {}): Schema {
  const { text, ...others } = buildNodes(media)
  return new Schema({ nodes: { ...withKept({ ...others, ...extensions }), text: text ?? { group: 'inline' } }, marks: withKept(MARKS) })
}
