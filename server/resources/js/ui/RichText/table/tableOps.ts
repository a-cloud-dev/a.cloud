import type { Node as PmNode } from 'prosemirror-model'
import { TextSelection, type Command, type EditorState } from 'prosemirror-state'
import { CellSelection, TableMap, addColumn, addRow, type TableRect } from 'prosemirror-tables'

type TableAt = { pos: number; node: PmNode; map: TableMap }

export function tableAt(state: EditorState): TableAt | null {
  const { $from } = state.selection
  for (let depth = $from.depth; depth > 0; depth -= 1) {
    const node = $from.node(depth)
    if (node.type.name === 'table') return { pos: $from.before(depth), node, map: TableMap.get(node) }
  }
  return null
}

function rectOf(found: TableAt): TableRect {
  return { left: 0, top: 0, right: found.map.width, bottom: found.map.height, tableStart: found.pos + 1, map: found.map, table: found.node }
}

export function insertColumnAt(index: number): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found) return false
    if (dispatch) dispatch(addColumn(state.tr, rectOf(found), Math.min(Math.max(index, 0), found.map.width)))
    return true
  }
}

export function insertRowAt(index: number): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found) return false
    if (dispatch) dispatch(addRow(state.tr, rectOf(found), Math.min(Math.max(index, 0), found.map.height)))
    return true
  }
}

export function setWidths(widths: readonly number[], history = false): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found) return false
    if (dispatch) dispatch(state.tr.setNodeMarkup(found.pos, undefined, { ...found.node.attrs, widths: [...widths] }).setMeta('addToHistory', history))
    return true
  }
}

export function setRowHeight(rowIndex: number, height: number | null): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    const row = found?.node.maybeChild(rowIndex)
    if (!found || !row) return false
    let pos = found.pos + 1
    for (let index = 0; index < rowIndex; index += 1) pos += found.node.child(index).nodeSize
    if (dispatch) dispatch(state.tr.setNodeMarkup(pos, undefined, { ...row.attrs, height: height === null ? null : Math.max(12, Math.round(height * 10) / 10) }))
    return true
  }
}

function hasMergedCells(table: PmNode): boolean {
  let merged = false
  table.descendants((node) => {
    if (node.type.name === 'tableCell' && (Number(node.attrs.colspan) > 1 || Number(node.attrs.rowspan) > 1)) merged = true
    return !merged
  })
  return merged
}

export function canReorder(found: TableAt): boolean {
  return !hasMergedCells(found.node)
}

function moved<T>(items: readonly T[], from: number, to: number): T[] {
  const copy = [...items]
  const [item] = copy.splice(from, 1)
  if (item !== undefined) copy.splice(to, 0, item)
  return copy
}

function replaceTable(state: EditorState, found: TableAt, table: PmNode) {
  const tr = state.tr.replaceWith(found.pos, found.pos + found.node.nodeSize, table)
  return tr.setSelection(TextSelection.near(tr.doc.resolve(found.pos + 3)))
}

export function restoreTable(snapshot: PmNode): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found) return false
    if (dispatch) dispatch(replaceTable(state, found, snapshot).setMeta('addToHistory', false))
    return true
  }
}

export function moveColumn(from: number, to: number): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found || !canReorder(found) || from === to) return false
    const rows: PmNode[] = []
    found.node.forEach((row) => {
      const cells: PmNode[] = []
      row.forEach((cell) => cells.push(cell))
      rows.push(row.type.create(row.attrs, moved(cells, from, to)))
    })
    const widths = Array.isArray(found.node.attrs.widths) ? moved(found.node.attrs.widths, from, to) : found.node.attrs.widths
    if (dispatch) dispatch(replaceTable(state, found, found.node.type.create({ ...found.node.attrs, widths }, rows)))
    return true
  }
}

export function moveRow(from: number, to: number): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found || !canReorder(found) || from === to) return false
    const rows: PmNode[] = []
    found.node.forEach((row) => rows.push(row))
    if (dispatch) dispatch(replaceTable(state, found, found.node.type.create(found.node.attrs, moved(rows, from, to))))
    return true
  }
}

export function selectColumn(index: number): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found || index < 0 || index >= found.map.width) return false
    const start = found.pos + 1
    const top = found.map.map[index]
    const bottom = found.map.map[(found.map.height - 1) * found.map.width + index]
    if (top === undefined || bottom === undefined) return false
    const anchor = state.doc.resolve(start + top)
    const head = state.doc.resolve(start + bottom)
    if (dispatch) dispatch(state.tr.setSelection(new CellSelection(anchor, head)))
    return true
  }
}

export function selectRow(index: number): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    if (!found || index < 0 || index >= found.map.height) return false
    const start = found.pos + 1
    const left = found.map.map[index * found.map.width]
    const right = found.map.map[index * found.map.width + found.map.width - 1]
    if (left === undefined || right === undefined) return false
    const anchor = state.doc.resolve(start + left)
    const head = state.doc.resolve(start + right)
    if (dispatch) dispatch(state.tr.setSelection(new CellSelection(anchor, head)))
    return true
  }
}

export function selectedCells(state: EditorState): { pos: number; node: PmNode }[] {
  const cells: { pos: number; node: PmNode }[] = []
  if (state.selection instanceof CellSelection) {
    state.selection.forEachCell((node, pos) => cells.push({ pos, node }))
    return cells
  }
  const { $from } = state.selection
  for (let depth = $from.depth; depth > 0; depth -= 1) {
    if ($from.node(depth).type.name === 'tableCell') return [{ pos: $from.before(depth), node: $from.node(depth) }]
  }
  return cells
}

export function setCellBackground(color: string | null): Command {
  return (state, dispatch) => {
    const cells = selectedCells(state)
    if (cells.length === 0) return false
    if (dispatch) {
      const tr = state.tr
      for (const cell of cells) tr.setNodeMarkup(cell.pos, undefined, { ...cell.node.attrs, background: color })
      dispatch(tr)
    }
    return true
  }
}

export function setCellVAlign(value: 'top' | 'center' | 'bottom'): Command {
  return (state, dispatch) => {
    const cells = selectedCells(state)
    if (cells.length === 0) return false
    if (dispatch) {
      const tr = state.tr
      for (const cell of cells) tr.setNodeMarkup(cell.pos, undefined, { ...cell.node.attrs, vAlign: value })
      dispatch(tr)
    }
    return true
  }
}

export function toggleHeaderRow(): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    const first = found?.node.firstChild
    if (!found || !first) return false
    if (dispatch) dispatch(state.tr.setNodeMarkup(found.pos + 1, undefined, { ...first.attrs, header: !first.attrs.header }))
    return true
  }
}

