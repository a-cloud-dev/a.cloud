export type Fitted = { grow?: boolean; figures?: boolean; hideOnNarrow?: boolean }

export const COLUMN_WIDTH = { fixed: 144, figures: 96, grow: 256 }

function widthOf(column: Fitted): number {
  if (column.grow) return COLUMN_WIDTH.grow
  return column.figures ? COLUMN_WIDTH.figures : COLUMN_WIDTH.fixed
}

export const leastWidth = (columns: readonly Fitted[]): number => columns.reduce((sum, column) => sum + widthOf(column), 0)

export function fittingColumns<C extends Fitted>(columns: readonly C[], room: number): readonly C[] {
  if (room <= 0 || leastWidth(columns) <= room) return columns
  const at = columns.findLastIndex((column) => column.hideOnNarrow)
  return at < 0 ? columns : fittingColumns([...columns.slice(0, at), ...columns.slice(at + 1)], room)
}
