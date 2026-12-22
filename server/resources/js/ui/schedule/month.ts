import { packBars } from './bars'
import { isBar, type Item } from './items'

export type MonthBar = {
  item: Item
  fromColumn: number
  toColumn: number
  lane: number
  continuesBefore: boolean
  continuesAfter: boolean
}

export type MonthLine = { item: Item; column: number; lane: number; continuesBefore: boolean; continuesAfter: boolean }

export type MonthWeek = { weekStart: number; bars: MonthBar[]; lines: MonthLine[]; more: number[]; totals: number[] }

function placeDay(
  barEntries: readonly { item: Item; lane: number }[],
  lines: readonly Item[],
  capacity: number,
): { bars: Map<string, number>; lines: Map<string, number>; total: number } {
  const total = barEntries.length + lines.length
  const visible = total <= capacity ? capacity : capacity - 1
  const slots: (string | null)[] = Array.from({ length: Math.max(0, visible) }, () => null)
  const barLanes = new Map<string, number>()
  const lineLanes = new Map<string, number>()
  const overflowing: Item[] = []
  for (const entry of barEntries) {
    if (entry.lane < slots.length) {
      slots[entry.lane] = entry.item.key
      barLanes.set(entry.item.key, entry.lane)
    } else overflowing.push(entry.item)
  }
  const fill = (item: Item, into: Map<string, number>) => {
    const free = slots.indexOf(null)
    if (free === -1) return
    slots[free] = item.key
    into.set(item.key, free)
  }
  overflowing.forEach((item) => fill(item, barLanes))
  lines.forEach((item) => fill(item, lineLanes))
  return { bars: barLanes, lines: lineLanes, total }
}

export function layoutMonthWeek(items: readonly Item[], weekStart: number, capacity: number): MonthWeek {
  const weekEnd = weekStart + 7
  const barSegments = packBars(items, weekStart, weekEnd)
  const lineSource = items
    .filter((o) => !isBar(o) && o.startDay < weekEnd && o.endDay > weekStart)
    .sort((a, b) => a.startMs - b.startMs || (a.key < b.key ? -1 : 1))
  const bars: MonthBar[] = []
  const lines: MonthLine[] = []
  const more: number[] = []
  const totals: number[] = []
  const perDayBars = new Map<string, Map<number, number>>()
  for (let column = 0; column < 7; column += 1) {
    const day = weekStart + column
    const barEntries = barSegments.filter((s) => s.startDay <= day && s.endDay > day).map((s) => ({ item: s.item, lane: s.lane }))
    const dayLines = lineSource.filter((o) => day >= o.startDay && day < o.endDay)
    const placed = placeDay(barEntries, dayLines, capacity)
    totals.push(placed.total)
    more.push(placed.total - placed.bars.size - placed.lines.size)
    placed.bars.forEach((lane, id) => {
      const days = perDayBars.get(id) ?? new Map<number, number>()
      days.set(column, lane)
      perDayBars.set(id, days)
    })
    for (const item of dayLines) {
      const lane = placed.lines.get(item.key)
      if (lane === undefined) continue
      lines.push({ item, column, lane, continuesBefore: day > item.startDay, continuesAfter: day < item.endDay - 1 })
    }
  }
  for (const segment of barSegments) {
    const days = perDayBars.get(segment.item.key)
    if (!days) continue
    let run: MonthBar | null = null
    for (let column = segment.startDay - weekStart; column < segment.endDay - weekStart; column += 1) {
      const lane = days.get(column)
      if (lane === undefined) {
        run = null
        continue
      }
      if (run && run.lane === lane && run.toColumn === column - 1) {
        run.toColumn = column
        run.continuesAfter = segment.continuesAfter || column < segment.endDay - weekStart - 1
        continue
      }
      run = {
        item: segment.item,
        fromColumn: column,
        toColumn: column,
        lane,
        continuesBefore: segment.continuesBefore || column > segment.startDay - weekStart,
        continuesAfter: segment.continuesAfter || column < segment.endDay - weekStart - 1,
      }
      bars.push(run)
    }
  }
  return { weekStart, bars, lines, more, totals }
}
