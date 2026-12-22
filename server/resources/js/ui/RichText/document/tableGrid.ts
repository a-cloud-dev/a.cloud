import type { DocNode } from '../model/wire'
import { MAX_TABLE_CELLS } from './limits'

const span = (cell: DocNode, name: 'colspan' | 'rowspan'): number => Number(cell.attrs?.[name] ?? 1)

export function fitsGrid(table: DocNode): boolean {
  const rows = (table.content ?? []).map((row) => row.content ?? [])
  const covered = rows.flat().reduce((sum, cell) => sum + span(cell, 'colspan') * span(cell, 'rowspan'), 0)
  if (covered > MAX_TABLE_CELLS) return false
  const widths = rows.map(() => 0)
  rows.forEach((cells, row) => {
    for (const cell of cells) for (let below = row; below < Math.min(rows.length, row + span(cell, 'rowspan')); below += 1) widths[below] = (widths[below] ?? 0) + span(cell, 'colspan')
  })
  return widths.reduce((widest, width) => Math.max(widest, width), 0) * rows.length <= MAX_TABLE_CELLS
}
