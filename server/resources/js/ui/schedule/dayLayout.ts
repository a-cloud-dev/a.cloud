import { packColumns, type Placement } from './columns'
import { segmentsForDay, type Segment } from './day'
import type { Item } from './items'

export type Block = Segment & { column: number; columns: number; span: number }

export type DayLayout = { day: number; blocks: Block[] }

export function layoutDay(items: readonly Item[], zone: string, day: number, minLengthMinutes: number): DayLayout {
  const segments = segmentsForDay(items, zone, day)
  const byId = new Map(segments.map((segment) => [segment.item.key, segment]))
  const placements: Placement[] = packColumns(
    segments.map((segment) => ({ id: segment.item.key, start: segment.startMinute, end: segment.endMinute })),
    minLengthMinutes,
  )
  const blocks: Block[] = []
  for (const placement of placements) {
    const segment = byId.get(placement.id)
    if (segment) blocks.push({ ...segment, column: placement.column, columns: placement.columns, span: placement.span })
  }
  return { day, blocks }
}

export function layoutDays(items: readonly Item[], zone: string, days: readonly number[], minLengthMinutes: number): DayLayout[] {
  return days.map((day) => layoutDay(items, zone, day, minLengthMinutes))
}
