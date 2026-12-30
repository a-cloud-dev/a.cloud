type Fitted = { grow?: boolean | 'small'; figures?: boolean; hideOnNarrow?: boolean }

const COLUMN_WIDTH = { fixed: 144, figures: 96, small: 160, grow: 256 }
const TIGHT_WIDTH = { fixed: 104, figures: 72, small: 112, grow: 128 }
const PHONE_ROOM = 480

const kindOf = ({ grow, figures }: Fitted): keyof typeof COLUMN_WIDTH => (grow ? (grow === 'small' ? 'small' : 'grow') : figures ? 'figures' : 'fixed')

export function widthOf(column: Fitted, ease = 1): number {
  const kind = kindOf(column)
  return Math.floor(TIGHT_WIDTH[kind] + (COLUMN_WIDTH[kind] - TIGHT_WIDTH[kind]) * ease)
}

export const leastWidth = (columns: readonly Fitted[], ease = 1): number => columns.reduce((sum, column) => sum + widthOf(column, ease), 0)

export function smallWidth(columns: readonly Fitted[], room: number, ease = 1): number {
  const sharing = columns.filter((column) => column.grow).length
  return widthOf({ grow: 'small' }, ease) + Math.floor(Math.max(0, room - leastWidth(columns, ease)) / Math.max(1, sharing))
}

export function easeOf(columns: readonly Fitted[], room: number): number {
  const [least, wanted] = [leastWidth(columns, 0), leastWidth(columns)]
  if (room <= 0 || room >= PHONE_ROOM || room >= wanted || room < least) return 1
  return (room - least) / (wanted - least)
}

export function fittingColumns<C extends Fitted>(columns: readonly C[], room: number): readonly C[] {
  if (room <= 0 || leastWidth(columns) <= room) return columns
  const at = columns.findLastIndex((column) => column.hideOnNarrow)
  return at < 0 ? columns : fittingColumns([...columns.slice(0, at), ...columns.slice(at + 1)], room)
}
