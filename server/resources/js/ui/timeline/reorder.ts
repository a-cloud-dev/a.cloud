import type { Line } from './rows'
import { ROW } from './types'

export type Reorder = { id: string; parent: string | null; before: string | null }

type Node = { id: string; parent?: string }

export type Drop = { move: Reorder; line: number | null; depth: number; into: string | null }

function inside(rows: readonly Node[], id: string | null, ancestor: string): boolean {
  const parents = new Map(rows.map((row) => [row.id, row.parent]))
  const walked = new Set<string>()
  for (let next = id ?? undefined; next !== undefined && !walked.has(next); next = parents.get(next)) {
    if (next === ancestor) return true
    walked.add(next)
  }
  return false
}

export function reordered<T extends Node>(rows: readonly T[], { id, parent, before }: Reorder): readonly T[] {
  const row = rows.find((each) => each.id === id)
  if (!row || before === id || inside(rows, parent, id)) return rows
  const rest = rows.filter((each) => each.id !== id)
  const at = before === null ? rest.length : rest.findIndex((each) => each.id === before)
  return rest.toSpliced(at < 0 ? rest.length : at, 0, { ...row, parent: parent ?? undefined })
}

const siblings = (rows: readonly Node[], parent: string | undefined) => rows.filter((row) => row.parent === parent)

const after = (rows: readonly Node[], row: Node): string | null => {
  const level = siblings(rows, row.parent)
  return level[level.findIndex((each) => each.id === row.id) + 1]?.id ?? null
}

export function stepped(rows: readonly Node[], id: string, key: string): Reorder | null {
  const row = rows.find((each) => each.id === id)
  if (!row) return null
  const level = siblings(rows, row.parent)
  const at = level.findIndex((each) => each.id === id)
  const previous = level[at - 1]
  const next = level[at + 1]
  const parent = row.parent ?? null
  if (key === 'ArrowUp') return previous ? { id, parent, before: previous.id } : null
  if (key === 'ArrowDown') return next ? { id, parent, before: after(rows, next) } : null
  if (key === 'ArrowRight') return previous && previous.parent === undefined && siblings(rows, id).length === 0 ? { id, parent: previous.id, before: null } : null
  const holder = key === 'ArrowLeft' ? rows.find((each) => each.id === row.parent) : undefined
  return holder ? { id, parent: holder.parent ?? null, before: after(rows, holder) } : null
}

export function dropAt<T extends Node>(lines: readonly Line<T>[], id: string, y: number): Drop | null {
  const rows = lines.map((line) => line.row)
  const from = lines.find((line) => line.row.id === id)
  if (!from) return null
  const holds = from.parent
  let at = Math.max(0, Math.min(lines.length - 1, Math.floor(y / ROW)))
  let part = y >= lines.length * ROW ? 1 : y / ROW - at
  if (holds) while (at > 0 && (lines[at]?.depth ?? 0) > from.depth) [at, part] = [at - 1, 1]
  const target = lines[at]
  if (!target || inside(rows, target.row.id, id)) return null
  const done = (move: Reorder, line: number | null, depth: number, into: string | null = null): Drop | null => {
    const stays = (from.row.parent ?? null) === move.parent && (into === null ? after(rows, from.row) === move.before : true)
    return stays ? null : { move, line, depth, into }
  }
  if (!holds && target.depth === 0 && part >= 0.25 && part <= 0.75) return done({ id, parent: target.row.id, before: null }, null, 1, target.row.id)
  const parent = target.row.parent ?? null
  if (part < 0.5) return done({ id, parent, before: target.row.id }, at, target.depth)
  const child = lines[at + 1]
  if (!holds && child && child.row.parent === target.row.id) return done({ id, parent: target.row.id, before: child.row.id === id ? after(rows, from.row) : child.row.id }, at + 1, child.depth)
  let end = at + 1
  while ((lines[end]?.depth ?? 0) > target.depth) end++
  const next = after(rows, target.row)
  return done({ id, parent, before: next === id ? after(rows, from.row) : next }, end, target.depth)
}
