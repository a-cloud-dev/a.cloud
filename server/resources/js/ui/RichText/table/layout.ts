import type { EditorView } from 'prosemirror-view'
import { PX_PER_PT } from '../schema/units'
import { canReorder, tableAt } from './tableOps'

export type TableLayout = {
  pos: number
  left: number
  top: number
  width: number
  height: number
  columns: { x: number; width: number }[]
  rows: { y: number; height: number }[]
  canReorder: boolean
}

export function sameLayout(a: TableLayout | null, b: TableLayout | null): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}

export function measureTable(view: EditorView): TableLayout | null {
  const found = tableAt(view.state)
  if (!found) return null
  const dom = view.nodeDOM(found.pos)
  if (!(dom instanceof HTMLTableElement)) return null
  const widths = Array.isArray(found.node.attrs.widths) ? found.node.attrs.widths.filter((value): value is number => typeof value === 'number') : []
  const first = dom.rows[0]
  const measured = first ? Array.from(first.cells, (cell) => ({ x: dom.offsetLeft + cell.offsetLeft, width: cell.offsetWidth })) : []
  let x = dom.offsetLeft
  const columns = widths.length === found.map.width ? widths.map((value) => {
    const column = { x, width: value * PX_PER_PT }
    x += column.width
    return column
  }) : measured
  const rows = Array.from(dom.rows)
    .filter((row) => row.dataset.gap === undefined)
    .map((row) => ({ y: dom.offsetTop + row.offsetTop, height: row.offsetHeight }))
  return { pos: found.pos, left: dom.offsetLeft, top: dom.offsetTop, width: dom.offsetWidth, height: dom.offsetHeight, columns, rows, canReorder: canReorder(found) }
}
