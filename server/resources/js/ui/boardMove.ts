export type BoardColumn = { id: string; title: string }
export type BoardCard = { id: string; column: string; title: string; meta?: string }
export type BoardMove = { card: string; column: string; index: number }
export type Row = { index: number; top: number; bottom: number }

export function moved(cards: readonly BoardCard[], move: BoardMove): readonly BoardCard[] {
  const card = cards.find((candidate) => candidate.id === move.card)
  if (!card) return cards
  const rest = cards.filter((candidate) => candidate.id !== move.card)
  const column = rest.filter((candidate) => candidate.column === move.column)
  const before = column[move.index]
  const last = column.at(-1)
  const at = before ? rest.indexOf(before) : last ? rest.indexOf(last) + 1 : rest.length
  return [...rest.slice(0, at), { ...card, column: move.column }, ...rest.slice(at)]
}

export function steer(columns: readonly BoardColumn[], cards: readonly BoardCard[], target: BoardMove, key: string): BoardMove {
  const at = columns.findIndex((column) => column.id === target.column)
  const size = (column: string) => cards.filter((card) => card.column === column && card.id !== target.card).length
  const side = key === 'ArrowLeft' ? -1 : key === 'ArrowRight' ? 1 : 0
  const column = columns[at + side]?.id ?? target.column
  const step = key === 'ArrowUp' ? -1 : key === 'ArrowDown' ? 1 : 0
  return { card: target.card, column, index: Math.min(Math.max(target.index + step, 0), size(column)) }
}

export function dropIndex(rows: readonly Row[], pointer: number, view: { top: number; bottom: number }): number {
  const seen = rows.filter((row) => row.bottom > view.top && row.top < view.bottom)
  const below = seen.find((row) => pointer < (row.top + row.bottom) / 2)
  if (below) return below.index
  const last = seen.at(-1)
  return last ? last.index + 1 : 0
}

export function withoutDragged(index: number, dragged: number): number {
  return dragged >= 0 && dragged < index ? index - 1 : index
}
