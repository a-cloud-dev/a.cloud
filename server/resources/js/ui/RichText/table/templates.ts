import type { Command } from 'prosemirror-state'
import { tableAt } from './tableOps'

export type TableTemplate = { id: string; header: string | null; band: string | null }

export const TABLE_TEMPLATES: readonly TableTemplate[] = [
  { id: 'plain', header: null, band: null },
  { id: 'header', header: '#d2e3fc', band: null },
  { id: 'banded', header: '#d2e3fc', band: '#f1f3f4' },
  { id: 'gray', header: '#e8eaed', band: '#f8f9fa' },
  { id: 'green', header: '#ceead6', band: '#f1f8f4' },
  { id: 'amber', header: '#fde293', band: '#fef7e0' },
]

export function backgroundFor(template: TableTemplate, row: number): string | null {
  if (row === 0 && template.header) return template.header
  if (template.band && row > 0 && row % 2 === 0) return template.band
  return null
}

export function applyTemplate(template: TableTemplate, history = true): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found) return false
    if (dispatch) {
      const tr = state.tr
      let rowPos = found.pos + 1
      found.node.forEach((row, _offset, rowIndex) => {
        tr.setNodeMarkup(rowPos, undefined, { ...row.attrs, header: rowIndex === 0 && template.header !== null })
        let cellPos = rowPos + 1
        row.forEach((cell) => {
          tr.setNodeMarkup(cellPos, undefined, { ...cell.attrs, background: backgroundFor(template, rowIndex) })
          cellPos += cell.nodeSize
        })
        rowPos += row.nodeSize
      })
      dispatch(tr.setMeta('addToHistory', history))
    }
    return true
  }
}
