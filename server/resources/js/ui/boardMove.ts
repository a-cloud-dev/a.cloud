import type { Signal } from './theme/signal'

export type BoardColumn = { id: string; title: string; signal?: Signal; limit?: number; add?: string }
export type BoardLane = { id: string; title: string }
export type BoardCard = { id: string; column: string; title: string; meta?: string; lane?: string }
export type BoardMove = { card: string; column: string; index: number; lane?: string }
export type Row = { index: number; top: number; bottom: number }

export const cellOf = (column: string, lane: string | undefined): string => JSON.stringify([column, lane ?? null])

const inCell = (card: BoardCard, move: BoardMove) => card.column === move.column && card.lane === move.lane

export function moved<C extends BoardCard>(cards: readonly C[], move: BoardMove): readonly C[] {
  const card = cards.find((candidate) => candidate.id === move.card)
  if (!card) return cards
  const rest = cards.filter((candidate) => candidate.id !== move.card)
  const cell = rest.filter((candidate) => inCell(candidate, move))
  const before = cell[move.index]
  const last = cell.at(-1)
  const at = before ? rest.indexOf(before) : last ? rest.indexOf(last) + 1 : rest.length
  return [...rest.slice(0, at), { ...card, column: move.column, lane: move.lane }, ...rest.slice(at)]
}

export function steer(columns: readonly BoardColumn[], cards: readonly BoardCard[], target: BoardMove, key: string, lanes: readonly BoardLane[] = []): BoardMove {
  const size = (column: string, lane: string | undefined) => cards.filter((card) => card.column === column && card.lane === lane && card.id !== target.card).length
  const at = columns.findIndex((column) => column.id === target.column)
  const side = key === 'ArrowLeft' ? -1 : key === 'ArrowRight' ? 1 : 0
  const column = columns[at + side]?.id ?? target.column
  const step = key === 'ArrowUp' ? -1 : key === 'ArrowDown' ? 1 : 0
  const index = target.index + step
  const beyond = index < 0 || index > size(column, target.lane)
  const next = beyond ? lanes[lanes.findIndex((lane) => lane.id === target.lane) + step] : undefined
  if (next) return { card: target.card, column, lane: next.id, index: step < 0 ? size(column, next.id) : 0 }
  return { ...target, column, index: Math.min(Math.max(index, 0), size(column, target.lane)) }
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
