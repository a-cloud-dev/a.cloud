export type RowLike = { id: string; parent?: string }

export type Line<R> = { row: R; depth: number; parent: boolean }

export function visibleRows<R extends RowLike>(rows: readonly R[], folded: (row: R) => boolean): Line<R>[] {
  const ids = new Set(rows.map((row) => row.id))
  const under = new Map<string, R[]>()
  for (const row of rows) {
    if (row.parent === undefined || !ids.has(row.parent)) continue
    const held = under.get(row.parent)
    if (held) held.push(row)
    else under.set(row.parent, [row])
  }
  const reached = new Set<string>()
  const lines: Line<R>[] = []
  const add = (row: R, depth: number, hidden: boolean) => {
    if (reached.has(row.id)) return
    reached.add(row.id)
    const children = under.get(row.id) ?? []
    if (!hidden) lines.push({ row, depth, parent: children.length > 0 })
    for (const child of children) add(child, depth + 1, hidden || folded(row))
  }
  for (const row of rows) if (row.parent === undefined || !ids.has(row.parent)) add(row, 0, false)
  for (const row of rows) add(row, 0, false)
  return lines
}
