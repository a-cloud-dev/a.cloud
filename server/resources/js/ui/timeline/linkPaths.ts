import type { Line } from './rows'
import { ROW, spanOf, type TimelineLink, type TimelineRow } from './types'

const STUB = 9
const AIR = 6
const FARTHEST = 320
const REACH = 5

export type Point = readonly [number, number]

export type Bar = { row: number; from: number; to: number }

export function route([x1, y1]: Point, [x2, y2]: Point, bars: readonly Bar[]): Point[] {
  const exit = x1 + STUB
  const entry = x2 - STUB
  const [low, high] = [Math.min(y1, y2), Math.max(y1, y2)]
  const between = bars.filter((bar) => bar.row * ROW + ROW / 2 > low && bar.row * ROW + ROW / 2 < high)
  const detour = (x: number) => Math.abs(x - exit) + Math.abs(x - entry)
  const free = [exit, entry, ...between.flatMap((bar) => [bar.from - AIR, bar.to + AIR])].filter((x) => between.every((bar) => x <= bar.from - AIR || x >= bar.to + AIR))
  const best = free.toSorted((a, b) => detour(a) - detour(b) || Math.abs(a - exit) - Math.abs(b - exit))[0]
  const x = best === undefined || detour(best) - Math.abs(entry - exit) > FARTHEST ? exit : best
  if (between.length === 0 && x2 - x1 >= STUB && entry < exit) return [[x1, y1], [(x1 + x2) / 2, y1], [(x1 + x2) / 2, y2], [x2, y2]]
  if (x >= exit && x <= entry) return [[x1, y1], [x, y1], [x, y2], [x2, y2]]
  const half = y2 < y1 ? -ROW / 2 : ROW / 2
  const first: Point[] = x >= exit ? [[x1, y1], [x, y1]] : [[x1, y1], [exit, y1], [exit, y1 + half], [x, y1 + half]]
  const last: Point[] = x <= entry ? [[x, y2], [x2, y2]] : [[x, y2 - half], [entry, y2 - half], [entry, y2], [x2, y2]]
  return [...first, ...last]
}

export function pathOf(points: readonly Point[]): string {
  return points.reduce((path, [x, y], at) => {
    const [px, py] = points[at - 1] ?? [x, y]
    if (at === 0) return `M${x},${y}`
    if (x === px && y === py) return path
    return x === px ? `${path}V${y}` : `${path}H${x}`
  }, '')
}

export function near(points: readonly Point[], x: number, y: number): boolean {
  return points.slice(1).some(([bx, by], at) => {
    const [ax, ay] = points[at] ?? [bx, by]
    return x >= Math.min(ax, bx) - REACH && x <= Math.max(ax, bx) + REACH && y >= Math.min(ay, by) - REACH && y <= Math.max(ay, by) + REACH
  })
}

export function middle(points: readonly Point[]): Point {
  const lengths = points.slice(1).map(([x, y], at) => Math.abs(x - (points[at]?.[0] ?? x)) + Math.abs(y - (points[at]?.[1] ?? y)))
  let left = lengths.reduce((sum, length) => sum + length, 0) / 2
  for (const [at, length] of lengths.entries()) {
    const [from, to] = [points[at], points[at + 1]]
    if (from && to && length >= left && length > 0) return [from[0] + ((to[0] - from[0]) * left) / length, from[1] + ((to[1] - from[1]) * left) / length]
    left -= length
  }
  return points[0] ?? [0, 0]
}

export type Joined = TimelineLink & { key: string; points: readonly Point[]; late: boolean }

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
  const bars = lines.flatMap(({ row }, at) => {
    const span = spanOf(row)
    return span ? [{ row: at, from: (span.start - from) * dayWidth, to: (span.end + 1 - from) * dayWidth }] : []
  })
  return links.flatMap(({ source, target }) => {
    const a = seen(source)
    const b = seen(target)
    if (a === undefined || b === undefined || a === b || Math.max(a, b) < window[0] || Math.min(a, b) > window[1]) return []
    const [first, second] = [lines[a], lines[b]].map((line) => (line ? spanOf(line.row) : null))
    if (!first || !second) return []
    const points = route([(first.end + 1 - from) * dayWidth, a * ROW + ROW / 2], [(second.start - from) * dayWidth, b * ROW + ROW / 2], bars)
    return [{ source, target, key: `${source}-${target}`, points, late: second.start <= first.end }]
  })
}
