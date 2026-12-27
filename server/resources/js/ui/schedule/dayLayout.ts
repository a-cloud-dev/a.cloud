import { packColumns, type Room } from './columns'
import { segmentsForDay, type Segment } from './day'
import type { Item } from './items'

export type Block = Segment & { left: number; width: number; isTitleOnly: boolean }

const SECOND_LINE = 2

type Rest = { items: Item[]; startMinute: number; endMinute: number; left: number; width: number }

export type DayLayout = { day: number; blocks: Block[]; rests: Rest[] }

type Spot = { start: number; left: number; width: number }

function isCovered(under: Spot, spots: readonly Spot[], titleLength: number): boolean {
  return spots.some((over) => over.start > under.start && over.start < under.start + SECOND_LINE * titleLength && over.left < under.left + under.width && over.left >= under.left)
}

export function layoutDay(items: readonly Item[], zone: string, day: number, room: Room): DayLayout {
  const segments = segmentsForDay(items, zone, day)
  const byId = new Map(segments.map((segment) => [segment.item.key, segment]))
  const { placements, gathered } = packColumns(
    segments.map((segment) => ({ id: segment.item.key, start: segment.startMinute, end: segment.endMinute })),
    room,
  )
  const spots = [...placements.map(({ id, left, width }) => ({ start: byId.get(id)?.startMinute ?? 0, left, width })), ...gathered]
  return {
    day,
    blocks: placements.flatMap(({ id, left, width }) => {
      const segment = byId.get(id)
      return segment ? [{ ...segment, left, width, isTitleOnly: isCovered({ start: segment.startMinute, left, width }, spots, room.titleLength) }] : []
    }),
    rests: gathered.map(({ ids, start, end, left, width }) => ({ items: ids.flatMap((id) => byId.get(id)?.item ?? []), startMinute: start, endMinute: end, left, width })),
  }
}

export function layoutDays(items: readonly Item[], zone: string, days: readonly number[], room: Room): DayLayout[] {
  return days.map((day) => layoutDay(items, zone, day, room))
}
