import type { RichBlock, RichCell, RichSpan } from './types'

export type Limits = { depth: number; pieces: number; characters: number }

export const LIMITS: Limits = { depth: 20, pieces: 100_000, characters: 2 * 1024 * 1024 }

type Budget = { pieces: number; characters: number; depth: number; cut: boolean }

function take(budget: Budget): boolean {
  if (budget.pieces <= 0) {
    budget.cut = true
    return false
  }
  budget.pieces -= 1
  return true
}

function text(value: string, budget: Budget): string {
  if (value.length <= budget.characters) {
    budget.characters -= value.length
    return value
  }
  const kept = value.slice(0, budget.characters)
  budget.characters = 0
  budget.cut = true
  return kept
}

function boundedSpans(spans: readonly RichSpan[], budget: Budget): RichSpan[] {
  const kept: RichSpan[] = []
  for (const span of spans) {
    if (budget.characters <= 0 && span.text !== '') budget.cut = true
    if (budget.cut || !take(budget)) break
    kept.push({ ...span, text: text(span.text, budget) })
  }
  return kept
}

function flattened(cells: readonly RichCell[], budget: Budget): RichBlock[] {
  const kept: RichBlock[] = []
  const waiting: RichBlock[] = cells.flatMap((cell) => [...cell.blocks]).reverse()
  while (waiting.length > 0 && !budget.cut) {
    const block = waiting.pop()
    if (!block) break
    if (block.table) {
      for (const row of [...block.table.rows].reverse()) for (const cell of [...row].reverse()) for (const inner of [...cell.blocks].reverse()) waiting.push(inner)
      if (!take(budget)) break
    } else if (take(budget)) {
      kept.push({ ...block, spans: boundedSpans(block.spans ?? [], budget) })
    }
  }
  return kept
}

function boundedBlocks(blocks: readonly RichBlock[], depth: number, budget: Budget): RichBlock[] {
  const kept: RichBlock[] = []
  for (const block of blocks) {
    if (budget.cut || !take(budget)) break
    if (!block.table) {
      kept.push({ ...block, spans: boundedSpans(block.spans ?? [], budget) })
      continue
    }
    if (depth >= budget.depth) {
      kept.push(...flattened(block.table.rows.flat(), budget))
      continue
    }
    const rows: RichCell[][] = []
    for (const row of block.table.rows) {
      if (budget.cut || !take(budget)) break
      const cells: RichCell[] = []
      for (const cell of row) {
        if (budget.cut || !take(budget)) break
        cells.push({ ...cell, blocks: boundedBlocks(cell.blocks, depth + 1, budget) })
      }
      rows.push(cells)
    }
    kept.push({ ...block, table: { ...block.table, rows } })
  }
  return kept
}

export function bounded(blocks: readonly RichBlock[], limits: Limits = LIMITS): { blocks: RichBlock[]; cut: boolean } {
  const budget: Budget = { ...limits, cut: false }
  const kept = boundedBlocks(blocks, 0, budget)
  return { blocks: kept, cut: budget.cut }
}
