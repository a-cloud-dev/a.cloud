import { cellName, columnName, MAX_COL, MAX_ROW, parseCell } from './model'

export type SortLevel = { column: string; order: 'asc' | 'desc' }
export const MAX_SORT_LEVELS = 8

export function sortRange(value: string) {
  const match = /^(\$?[A-Z]{1,3}\$?[1-9]\d{0,6}):(\$?[A-Z]{1,3}\$?[1-9]\d{0,6})$/i.exec(value.trim())
  if (!match) return null
  const start = parseCell(match[1].replaceAll('$', '').toUpperCase())
  const end = parseCell(match[2].replaceAll('$', '').toUpperCase())
  if (!start || !end || end.row <= start.row || end.col < start.col || end.row > MAX_ROW || end.col > MAX_COL) return null
  const width = end.col - start.col + 1
  const rows = end.row - start.row + 1
  if (width > 128 || rows * width > 250_000) return null
  return {
    reference: `${cellName(start.row, start.col)}:${cellName(end.row, end.col)}`,
    columns: Array.from({ length: width }, (_, index) => columnName(start.col + index)),
    rows,
  }
}

export function sortParameters(range: string, header: boolean, matchCase: boolean, levels: readonly SortLevel[]) {
  const source = sortRange(range)
  if (!source || (header && source.rows < 3) || !levels.length || levels.length > MAX_SORT_LEVELS) return null
  const columns = levels.map(({ column }) => column)
  if (new Set(columns).size !== columns.length || columns.some((column) => !source.columns.includes(column))) return null
  return { range: source.reference, header, matchCase, keys: levels.map(({ column, order }) => ({ column, order })) }
}
