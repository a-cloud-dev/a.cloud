export type Fitted = { grow?: boolean; hideOnNarrow?: boolean }

export const COLUMN_WIDTH = { fixed: 144, grow: 256 }

export const leastWidth = (columns: readonly Fitted[]): number => columns.reduce((sum, column) => sum + (column.grow ? COLUMN_WIDTH.grow : COLUMN_WIDTH.fixed), 0)

export function fittingColumns<C extends Fitted>(columns: readonly C[], room: number): readonly C[] {
  if (room <= 0 || leastWidth(columns) <= room) return columns
  const at = columns.findLastIndex((column) => column.hideOnNarrow)
  return at < 0 ? columns : fittingColumns([...columns.slice(0, at), ...columns.slice(at + 1)], room)
}
