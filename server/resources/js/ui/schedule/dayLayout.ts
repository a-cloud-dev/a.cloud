import { packColumns, type Room } from './columns'
import { segmentsForDay, type Segment } from './day'
import type { Item } from './items'

export type Block = Segment & { left: number; width: number }

export type Rest = { items: Item[]; startMinute: number; endMinute: number; left: number; width: number }

export type DayLayout = { day: number; blocks: Block[]; rests: Rest[] }

export function layoutDay(items: readonly Item[], zone: string, day: number, room: Room): DayLayout {
  const segments = segmentsForDay(items, zone, day)
  const byId = new Map(segments.map((segment) => [segment.item.key, segment]))
  const { placements, gathered } = packColumns(
    segments.map((segment) => ({ id: segment.item.key, start: segment.startMinute, end: segment.endMinute })),
    room,
  )
  return {
    day,
    blocks: placements.flatMap(({ id, left, width }) => {
      const segment = byId.get(id)
      return segment ? [{ ...segment, left, width }] : []
    }),
    rests: gathered.map(({ ids, start, end, left, width }) => ({ items: ids.flatMap((id) => byId.get(id)?.item ?? []), startMinute: start, endMinute: end, left, width })),
  }
}

export function layoutDays(items: readonly Item[], zone: string, days: readonly number[], room: Room): DayLayout[] {
  return days.map((day) => layoutDay(items, zone, day, room))
}
