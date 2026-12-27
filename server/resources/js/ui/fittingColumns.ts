type Fitted = { grow?: boolean | 'small'; figures?: boolean; hideOnNarrow?: boolean }

const COLUMN_WIDTH = { fixed: 144, figures: 96, small: 160, grow: 256 }

function widthOf(column: Fitted): number {
  if (column.grow) return column.grow === 'small' ? COLUMN_WIDTH.small : COLUMN_WIDTH.grow
  return column.figures ? COLUMN_WIDTH.figures : COLUMN_WIDTH.fixed
}

export const leastWidth = (columns: readonly Fitted[]): number => columns.reduce((sum, column) => sum + widthOf(column), 0)

export function smallWidth(columns: readonly Fitted[], room: number): number {
  const sharing = columns.filter((column) => column.grow).length
  return COLUMN_WIDTH.small + Math.floor(Math.max(0, room - leastWidth(columns)) / Math.max(1, sharing))
}

export function fittingColumns<C extends Fitted>(columns: readonly C[], room: number): readonly C[] {
  if (room <= 0 || leastWidth(columns) <= room) return columns
  const at = columns.findLastIndex((column) => column.hideOnNarrow)
  return at < 0 ? columns : fittingColumns([...columns.slice(0, at), ...columns.slice(at + 1)], room)
}
