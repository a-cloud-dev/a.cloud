import { packBars, type BarSegment } from './bars'
import { dayShape, wallMinute } from './day'
import { layoutDay, type DayLayout } from './dayLayout'
import type { Room } from './columns'
import { isDraft } from './draftPlace'
import { MINUTES_PER_DAY } from './geometry'
import type { Item } from './items'
import { zoneTable } from './time'
import type { ScheduleLane } from './types'

type Busy = { from: number; to: number; tentative: boolean }
type LaneSegments = { open: Array<[number, number]>; busy: Busy[] }

export function laneSegments(lane: ScheduleLane, zone: string, day: number): LaneSegments {
  const shape = dayShape(zone, day)
  const table = zoneTable(zone)
  const clip = (span: { start: string; end: string }): [number, number] | null => {
    const start = Date.parse(span.start)
    const end = Date.parse(span.end)
    if (!(start < shape.endMs && end > shape.startMs)) return null
    return [wallMinute(table, day, Math.max(start, shape.startMs)), end >= shape.endMs ? MINUTES_PER_DAY : wallMinute(table, day, end)]
  }
  return {
    open: lane.open.map(clip).filter((range) => range !== null),
    busy: lane.busy.flatMap((span) => {
      const range = clip(span)
      return range ? [{ from: range[0], to: range[1], tentative: span.tentative }] : []
    }),
  }
}

const itemsOf = (items: readonly Item[], { key }: ScheduleLane) => items.filter((item) => isDraft(item) || item.entry.lanes?.includes(key))

export function packLanes(items: readonly Item[], lanes: readonly ScheduleLane[], day: number): BarSegment[] {
  return lanes.flatMap((lane, column) => packBars(itemsOf(items, lane), day, day + 1).map((bar) => ({ ...bar, startDay: day + column, endDay: day + column + 1 })))
}

export function layoutLanes(items: readonly Item[], lanes: readonly ScheduleLane[], zone: string, day: number, room: Room): DayLayout[] {
  return lanes.map((lane) => layoutDay(itemsOf(items, lane), zone, day, room))
}

export function untold(busy: readonly Busy[], { blocks }: DayLayout): Busy[] {
  return busy.filter(({ from, to }) => to > from && !blocks.some((block) => block.startMinute <= from && to <= block.endMinute))
}
