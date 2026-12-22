import { isBar, type Item } from './items'
import { MS_DAY, MS_MINUTE, zoneTable, type ZoneTable } from './time'

export type DayShape = {
  day: number
  startMs: number
  endMs: number
  lengthMinutes: number
  irregular: { kind: 'gap' | 'fold'; fromMinute: number; toMinute: number } | null
}

export type Segment = {
  item: Item
  day: number
  startMinute: number
  endMinute: number
  continuesBefore: boolean
  continuesAfter: boolean
}

export function wallMinute(table: ZoneTable, day: number, ms: number): number {
  const minutes = (table.instantToLocal(ms) - day * MS_DAY) / MS_MINUTE
  return Math.min(1440, Math.max(0, minutes))
}

function findTransition(table: ZoneTable, from: number, to: number): number {
  let low = from
  let high = to
  const before = table.offsetAt(from)
  while (high - low > 1) {
    const mid = Math.floor((low + high) / 2)
    if (table.offsetAt(mid) === before) low = mid
    else high = mid
  }
  return high
}

export function dayShape(zone: string, day: number): DayShape {
  const table = zoneTable(zone)
  const startMs = table.localToInstant(day * MS_DAY)
  const endMs = table.localToInstant((day + 1) * MS_DAY)
  const lengthMinutes = Math.round((endMs - startMs) / MS_MINUTE)
  const offsetStart = table.offsetAt(startMs)
  const offsetEnd = table.offsetAt(endMs - 1)
  if (offsetStart === offsetEnd) return { day, startMs, endMs, lengthMinutes, irregular: null }
  const at = findTransition(table, startMs, endMs)
  const oldWall = (at + offsetStart - day * MS_DAY) / MS_MINUTE
  const newWall = (at + offsetEnd - day * MS_DAY) / MS_MINUTE
  const kind = newWall > oldWall ? 'gap' : 'fold'
  return { day, startMs, endMs, lengthMinutes, irregular: { kind, fromMinute: Math.min(oldWall, newWall), toMinute: Math.max(oldWall, newWall) } }
}

export function segmentsForDay(items: readonly Item[], zone: string, day: number): Segment[] {
  const table = zoneTable(zone)
  const out: Segment[] = []
  for (const item of items) {
    if (isBar(item)) continue
    if (day < item.startDay || day >= item.endDay) continue
    const first = day === item.startDay
    const last = day === item.endDay - 1
    const startMinute = first ? wallMinute(table, day, item.startMs) : 0
    const endMinute = last ? wallMinute(table, day, item.endMs) : 1440
    out.push({ item, day, startMinute, endMinute, continuesBefore: !first, continuesAfter: !last })
  }
  return out
}
