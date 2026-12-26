import type { Node as PmNode } from 'prosemirror-model'
import { TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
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

function onTable(run: (state: EditorState, found: TableAt) => Transaction | null): Command {
  return (state, dispatch) => {
    const found = tableAt(state)
    const tr = found && run(state, found)
    if (tr) dispatch?.(tr)
    return tr !== null
  }
}

const within = (index: number, count: number) => Math.min(Math.max(index, 0), count)

export const insertColumnAt = (index: number) => onTable(({ tr }, found) => addColumn(tr, rectOf(found), within(index, found.map.width)))

export const insertRowAt = (index: number) => onTable(({ tr }, found) => addRow(tr, rectOf(found), within(index, found.map.height)))

export const setWidths = (widths: readonly number[], history = false) =>
  onTable(({ tr }, { pos, node }) => tr.setNodeMarkup(pos, undefined, { ...node.attrs, widths: [...widths] }).setMeta('addToHistory', history))

export const setRowHeight = (rowIndex: number, height: number | null) =>
  onTable(({ tr }, { pos, node }) => {
    const row = node.maybeChild(rowIndex)
    if (!row) return null
    let start = pos + 1
    for (let index = 0; index < rowIndex; index += 1) start += node.child(index).nodeSize
    return tr.setNodeMarkup(start, undefined, { ...row.attrs, height: height === null ? null : Math.max(12, Math.round(height * 10) / 10) })
  })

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

export const restoreTable = (snapshot: PmNode) => onTable((state, found) => replaceTable(state, found, snapshot).setMeta('addToHistory', false))

export const moveColumn = (from: number, to: number) =>
  onTable((state, found) => {
    if (!canReorder(found) || from === to) return null
    const { type, attrs, children } = found.node
    const rows = children.map((row) => row.type.create(row.attrs, moved(row.children, from, to)))
    const widths = Array.isArray(attrs.widths) ? moved(attrs.widths, from, to) : attrs.widths
    return replaceTable(state, found, type.create({ ...attrs, widths }, rows))
  })

export const moveRow = (from: number, to: number) =>
  onTable((state, found) => {
    const { type, attrs, children } = found.node
    return canReorder(found) && from !== to ? replaceTable(state, found, type.create(attrs, moved(children, from, to))) : null
  })

function selectCells({ doc, tr }: EditorState, { pos, map }: TableAt, first: number, last: number): Transaction | null {
  const [anchor, head] = [map.map[first], map.map[last]]
  if (anchor === undefined || head === undefined) return null
  return tr.setSelection(new CellSelection(doc.resolve(pos + 1 + anchor), doc.resolve(pos + 1 + head)))
}

export const selectColumn = (index: number) =>
  onTable((state, found) => {
    const { width, height } = found.map
    return index < 0 || index >= width ? null : selectCells(state, found, index, (height - 1) * width + index)
  })

export const selectRow = (index: number) =>
  onTable((state, found) => {
    const { width, height } = found.map
    return index < 0 || index >= height ? null : selectCells(state, found, index * width, (index + 1) * width - 1)
  })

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

export function setCells(attrs: { background: string | null } | { vAlign: 'top' | 'center' | 'bottom' }): Command {
  return (state, dispatch) => {
    const cells = selectedCells(state)
    if (cells.length === 0) return false
    const tr = state.tr
    for (const { pos, node } of cells) tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs })
    dispatch?.(tr)
    return true
  }
}

export const toggleHeaderRow = () =>
  onTable(({ tr }, { pos, node }) => {
    const first = node.firstChild
    return first && tr.setNodeMarkup(pos + 1, undefined, { ...first.attrs, header: !first.attrs.header })
  })
