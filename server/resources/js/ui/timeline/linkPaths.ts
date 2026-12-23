import type { Line } from './rows'
import { ROW, spanOf, type TimelineLink, type TimelineRow } from './types'

const STUB = 9

export function linkPath(x1: number, y1: number, x2: number, y2: number): string {
  if (x2 >= x1 + STUB * 2) return `M${x1},${y1}H${x1 + STUB}V${y2}H${x2}`
  const between = y1 + (y2 < y1 ? -ROW / 2 : ROW / 2)
  return `M${x1},${y1}H${x1 + STUB}V${between}H${x2 - STUB}V${y2}H${x2}`
}

export type Joined = { key: string; path: string; head: string; late: boolean }

export function joined(links: readonly TimelineLink[], lines: readonly Line<TimelineRow>[], all: readonly TimelineRow[], from: number, dayWidth: number, window: readonly [number, number]): Joined[] {
  const parents = new Map(all.map((row) => [row.id, row.parent]))
  const places = new Map(lines.map((line, at) => [line.row.id, at]))
  const seen = (id: string): number | undefined => {
    const walked = new Set<string>()
    for (let next: string | undefined = id; next !== undefined && !walked.has(next); next = parents.get(next)) {
      walked.add(next)
      const at = places.get(next)
      if (at !== undefined) return at
    }
    return undefined
  }
  return links.flatMap(({ source, target }) => {
    const a = seen(source)
    const b = seen(target)
    if (a === undefined || b === undefined || a === b || Math.max(a, b) < window[0] || Math.min(a, b) > window[1]) return []
    const [first, second] = [lines[a], lines[b]].map((line) => (line ? spanOf(line.row) : null))
    if (!first || !second) return []
    const x2 = (second.start - from) * dayWidth
    const y2 = b * ROW + ROW / 2
    return [{ key: `${source}-${target}`, path: linkPath((first.end + 1 - from) * dayWidth, a * ROW + ROW / 2, x2, y2), head: `M${x2 - 5},${y2 - 4}L${x2},${y2}L${x2 - 5},${y2 + 4}`, late: second.start <= first.end }]
  })
}
