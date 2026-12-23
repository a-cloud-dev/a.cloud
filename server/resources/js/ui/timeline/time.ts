const DAY_MS = 86_400_000
const FAR = 3660

export type Scale = 'week' | 'month' | 'quarter'
export type Unit = 'day' | 'week' | 'month' | 'quarter' | 'year'
export type Span = { start: number; end: number }
export type Edge = 'move' | 'start' | 'end'

export const DAY_WIDTH: Record<Scale, number> = { week: 28, month: 8, quarter: 3 }

const ROOM: Record<Scale, number> = { week: 14, month: 45, quarter: 120 }

export const dayOf = (iso: string): number => Math.round(Date.parse(`${iso}T00:00:00Z`) / DAY_MS)

export const dateOf = (day: number): Date => new Date(day * DAY_MS)

export const isoOf = (day: number): string => dateOf(day).toISOString().slice(0, 10)

export const weekday = (day: number): number => (dateOf(day).getUTCDay() + 6) % 7

export const localDay = (now: number): number => {
  const date = new Date(now)
  return Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / DAY_MS)
}

const MONTHS: Record<'month' | 'quarter' | 'year', number> = { month: 1, quarter: 3, year: 12 }

function floor(unit: Unit, day: number): number {
  if (unit === 'day') return day
  if (unit === 'week') return day - weekday(day)
  const date = dateOf(day)
  return Date.UTC(date.getUTCFullYear(), Math.floor(date.getUTCMonth() / MONTHS[unit]) * MONTHS[unit], 1) / DAY_MS
}

function next(unit: Unit, start: number): number {
  if (unit === 'day') return start + 1
  if (unit === 'week') return start + 7
  const date = dateOf(start)
  return Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + MONTHS[unit], 1) / DAY_MS
}

export function segments(unit: Unit, from: number, to: number): (readonly [number, number])[] {
  const found: (readonly [number, number])[] = []
  for (let start = floor(unit, from); start < to; start = next(unit, start)) found.push([start, next(unit, start)])
  return found
}

export function rangeFor(days: readonly number[], today: number, scale: Scale, width: number): { from: number; to: number } {
  let low = today
  let high = today
  for (const day of days) {
    if (day < today - FAR || day > today + FAR) continue
    low = Math.min(low, day)
    high = Math.max(high, day)
  }
  const from = floor(scale === 'week' ? 'week' : 'month', low - ROOM[scale])
  return { from, to: Math.max(high + ROOM[scale], from + Math.ceil(width / DAY_WIDTH[scale])) }
}

export function shifted(edge: Edge, { start, end }: Span, by: number): Span {
  if (edge === 'move') return { start: start + by, end: end + by }
  if (edge === 'start') return { start: Math.min(start + by, end), end }
  return { start, end: Math.max(end + by, start) }
}
