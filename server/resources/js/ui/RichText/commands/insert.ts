import type { Node as PmNode } from 'prosemirror-model'
import { TextSelection, type Command } from 'prosemirror-state'
import { newId } from '../schema/units'

function makeTable(schema: PmNode['type']['schema'], rows: number, cols: number, contentWidthPt: number): PmNode | null {
  const { table, tableRow, tableCell, paragraph } = schema.nodes
  if (!table || !tableRow || !tableCell || !paragraph) return null
  const widths = Array.from({ length: cols }, () => Math.round((contentWidthPt / cols) * 10) / 10)
  const makeRow = (r: number) =>
    tableRow.create(
      { id: newId() },
      Array.from({ length: cols }, (_, c) => tableCell.create({ id: `${newId()}-${r}-${c}`, colspan: 1, rowspan: 1 }, paragraph.create({ id: newId() }))),
    )
  return table.create({ id: newId(), widths }, Array.from({ length: rows }, (_, r) => makeRow(r)))
}

export function insertTable(rows: number, cols: number, contentWidthPt: number): Command {
  return (state, dispatch) => {
    const table = makeTable(state.schema, rows, cols, contentWidthPt)
    if (!table) return false
    if (dispatch) {
      const { $from } = state.selection
      const insertAt = $from.parent.content.size === 0 && $from.depth === 1 ? $from.before() : $from.after(1)
      const replaceEmpty = $from.parent.content.size === 0 && $from.depth === 1
      const tr = replaceEmpty ? state.tr.replaceWith(insertAt, $from.after(1), table) : state.tr.insert(insertAt, table)
      tr.setSelection(TextSelection.near(tr.doc.resolve(insertAt + 3)))
      dispatch(tr.scrollIntoView())
    }
    return true
  }
}

export function insertPageBreak(): Command {
  return (state, dispatch) => {
    const type = state.schema.nodes.pageBreak
    const paragraph = state.schema.nodes.paragraph
    if (!type || !paragraph) return false
    if (dispatch) {
      const { $from } = state.selection
      if ($from.depth !== 1) return false
      const after = $from.after(1)
      const tr = state.tr.insert(after, [type.create({ id: newId() }), paragraph.create({ id: newId() })])
      tr.setSelection(TextSelection.near(tr.doc.resolve(after + 2)))
      dispatch(tr.scrollIntoView())
    }
    return true
  }
}

export function insertText(text: string): Command {
  return (state, dispatch) => {
    if (dispatch) dispatch(state.tr.insertText(text).scrollIntoView())
    return true
  }
}
