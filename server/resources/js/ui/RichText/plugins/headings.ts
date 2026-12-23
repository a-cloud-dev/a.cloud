import type { Node as PmNode } from 'prosemirror-model'
import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet } from 'prosemirror-view'
import { scrollToLocation } from '../../hooks/followLink'

export function addressOf(text: string): string {
  return text.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '')
}

function addresses(doc: PmNode): DecorationSet {
  const taken = new Map<string, number>()
  const marks: Decoration[] = []
  doc.descendants((node, pos) => {
    if (node.type.name !== 'heading') return true
    const address = addressOf(node.textContent)
    const count = (taken.get(address) ?? 0) + 1
    taken.set(address, count)
    if (address !== '') marks.push(Decoration.node(pos, pos + node.nodeSize, { id: count === 1 ? address : `${address}-${count}` }))
    return false
  })
  return DecorationSet.create(doc, marks)
}

export const headingAddresses = new Plugin({
  key: new PluginKey('richHeadings'),
  props: { decorations: (state) => addresses(state.doc) },
  view: (view) => {
    const cancel = scrollToLocation(view.dom.ownerDocument)
    return { destroy: cancel }
  },
})
