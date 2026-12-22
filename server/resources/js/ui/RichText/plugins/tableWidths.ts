import type { Node as PmNode } from 'prosemirror-model'
import { Plugin, PluginKey } from 'prosemirror-state'

export function fitWidths(widths: readonly number[] | null, columns: number, fallbackTotal: number): number[] {
  const total = widths && widths.length > 0 ? widths.reduce((sum, value) => sum + value, 0) : fallbackTotal
  if (widths && widths.length === columns) return [...widths]
  if (widths && widths.length > 0 && widths.length < columns) {
    const average = total / widths.length
    const added = Array.from({ length: columns - widths.length }, () => average)
    const all = [...widths, ...added]
    const scale = total / all.reduce((sum, value) => sum + value, 0)
    return all.map((value) => Math.round(value * scale * 10) / 10)
  }
  return Array.from({ length: columns }, () => Math.round((total / columns) * 10) / 10)
}

function columnCount(table: PmNode): number {
  let max = 0
  table.forEach((row) => {
    let count = 0
    row.forEach((cell) => {
      count += Number(cell.attrs.colspan) || 1
    })
    max = Math.max(max, count)
  })
  return max
}

function numbers(value: unknown): number[] | null {
  return Array.isArray(value) ? value.filter((item): item is number => typeof item === 'number') : null
}

export const tableWidths = new Plugin({
  key: new PluginKey('tableWidths'),
  appendTransaction(transactions, _old, state) {
    if (!transactions.some((tr) => tr.docChanged)) return null
    const tr = state.tr
    let changed = false
    state.doc.descendants((node, pos) => {
      if (node.type.name !== 'table') return true
      const columns = columnCount(node)
      const current = numbers(node.attrs.widths)
      if (current?.length === columns || columns === 0) return false
      tr.setNodeMarkup(pos, undefined, { ...node.attrs, widths: fitWidths(current, columns, 468) })
      changed = true
      return false
    })
    return changed ? tr.setMeta('addToHistory', false) : null
  },
})
