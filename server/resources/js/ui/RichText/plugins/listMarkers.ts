import type { Node as PmNode } from 'prosemirror-model'
import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet } from 'prosemirror-view'
import { asList } from '../schema/attrGuards'
import { computeMarkers, type ListEntry } from '../schema/listMarkers'

const TEXT_BLOCKS = new Set(['paragraph', 'heading'])

function build(doc: PmNode): DecorationSet {
  const entries: (ListEntry | null)[] = []
  const positions: { pos: number; node: PmNode; check: boolean }[] = []
  doc.descendants((node, pos) => {
    if (!TEXT_BLOCKS.has(node.type.name)) return true
    const list = asList(node.attrs.list)
    entries.push(list ? { key: '', level: list.level, list } : null)
    positions.push({ pos, node, check: list !== null && list.kind === 'bullet' && (list.text === '☐' || list.text === '☑') })
    return false
  })
  const markers = computeMarkers(entries)
  const decorations: Decoration[] = []
  positions.forEach(({ pos, node, check }, index) => {
    const marker = markers[index]
    if (!marker) return
    const attrs: Record<string, string> = check ? { 'data-check': marker === '☑' ? 'done' : 'open' } : { 'data-marker': marker }
    decorations.push(Decoration.node(pos, pos + node.nodeSize, attrs))
  })
  return DecorationSet.create(doc, decorations)
}

function touchesLists(tr: import('prosemirror-state').Transaction): boolean {
  let touched = false
  const check = (doc: PmNode, from: number, to: number) => {
    doc.nodesBetween(Math.max(0, from - 1), Math.min(doc.content.size, to + 1), (node) => {
      if (touched) return false
      if (TEXT_BLOCKS.has(node.type.name) && node.attrs.list) touched = true
      return !touched
    })
  }
  tr.mapping.maps.forEach((map, index) => {
    map.forEach((oldStart, oldEnd, newStart, newEnd) => {
      const before = tr.docs[index]
      if (before) check(before, oldStart, oldEnd)
      const after = tr.docs[index + 1] ?? tr.doc
      check(after, newStart, newEnd)
    })
  })
  return touched
}

const listMarkerKey = new PluginKey<DecorationSet>('listMarkers')

export const listMarkers = new Plugin<DecorationSet>({
  key: listMarkerKey,
  state: {
    init: (_config, state) => build(state.doc),
    apply: (tr, old) => {
      if (!tr.docChanged) return old
      return touchesLists(tr) ? build(tr.doc) : old.map(tr.mapping, tr.doc)
    },
  },
  props: { decorations: (state) => listMarkerKey.getState(state) },
})
