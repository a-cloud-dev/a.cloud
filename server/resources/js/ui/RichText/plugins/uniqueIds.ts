import { Plugin, PluginKey } from 'prosemirror-state'
import type { Node as PmNode } from 'prosemirror-model'
import { newId } from '../schema/units'

const IDENTIFIED = new Set(['paragraph', 'heading', 'table', 'tableRow', 'tableCell', 'pageBreak', 'opaqueBlock'])

type IdFix = { pos: number; id: string }

export function findIdFixes(doc: PmNode, makeId: () => string = newId): IdFix[] {
  const seen = new Set<string>()
  const fixes: IdFix[] = []
  doc.descendants((node, pos) => {
    if (!IDENTIFIED.has(node.type.name)) return
    const id = node.attrs.id
    if (typeof id === 'string' && id.length > 0 && !seen.has(id)) {
      seen.add(id)
      return
    }
    const fresh = makeId()
    seen.add(fresh)
    fixes.push({ pos, id: fresh })
  })
  return fixes
}

export const uniqueIds = new Plugin({
  key: new PluginKey('uniqueIds'),
  appendTransaction(transactions, _old, state) {
    if (!transactions.some((tr) => tr.docChanged)) return null
    const fixes = findIdFixes(state.doc)
    if (fixes.length === 0) return null
    const tr = state.tr
    for (const fix of fixes) {
      const node = tr.doc.nodeAt(fix.pos)
      if (node) tr.setNodeMarkup(fix.pos, undefined, { ...node.attrs, id: fix.id })
    }
    return tr.setMeta('addToHistory', false)
  },
})
