import { isBar, type Item } from './items'

export type BarSegment = {
  item: Item
  startDay: number
  endDay: number
  lane: number
  continuesBefore: boolean
  continuesAfter: boolean
}

export function compareBars(a: Item, b: Item): number {
  if (a.startDay !== b.startDay) return a.startDay - b.startDay
  const lengthA = a.endDay - a.startDay
  const lengthB = b.endDay - b.startDay
  if (lengthA !== lengthB) return lengthB - lengthA
  if (a.startMs !== b.startMs) return a.startMs - b.startMs
  return a.key < b.key ? -1 : a.key > b.key ? 1 : 0
}

export function packBars(items: readonly Item[], from: number, to: number): BarSegment[] {
  const bars = items.filter((o) => isBar(o) && o.startDay < to && o.endDay > from).sort(compareBars)
  const laneEnds: number[] = []
  return bars.map((item) => {
    const startDay = Math.max(item.startDay, from)
    const endDay = Math.min(item.endDay, to)
    let lane = laneEnds.findIndex((end) => end <= startDay)
    if (lane === -1) {
      lane = laneEnds.length
      laneEnds.push(endDay)
    } else laneEnds[lane] = endDay
    return { item, startDay, endDay, lane, continuesBefore: item.startDay < from, continuesAfter: item.endDay > to }
  })
}

export function barLaneCount(segments: readonly BarSegment[]): number {
  return segments.reduce((max, segment) => Math.max(max, segment.lane + 1), 0)
}
