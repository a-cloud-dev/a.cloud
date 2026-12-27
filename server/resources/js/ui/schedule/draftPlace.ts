import type { BarSegment } from './bars'
import type { DayLayout } from './dayLayout'
import { itemOf, type Item } from './items'
import type { ScheduleDraft } from './types'

const DRAFT_KEY = '\u0000draft'

export type Share = { left: number; width: number }

const isDraft = ({ key }: Item) => key === DRAFT_KEY

export function withDraft(items: readonly Item[], draft: ScheduleDraft | null, zone: string, now: number): readonly Item[] {
  const item = draft && itemOf({ ...draft, key: DRAFT_KEY, state: 'firm', editable: false }, zone, now)
  return item ? [...items, item] : items
}

export function takeDraft(layouts: readonly DayLayout[]): { layouts: readonly DayLayout[]; places: ReadonlyMap<number, Share> } {
  const places = new Map<number, Share>()
  for (const { day, blocks, rests } of layouts) {
    const own = blocks.find(({ item }) => isDraft(item)) ?? rests.find(({ items }) => items.some(isDraft))
    if (own) places.set(day, { left: own.left, width: own.width })
  }
  if (places.size === 0) return { layouts, places }
  return {
    layouts: layouts.map(({ day, blocks, rests }) => ({
      day,
      blocks: blocks.filter(({ item }) => !isDraft(item)),
      rests: rests.map((rest) => ({ ...rest, items: rest.items.filter((item) => !isDraft(item)) })).filter(({ items }) => items.length > 0),
    })),
    places,
  }
}

export function takeDraftBar(bars: readonly BarSegment[]): { bars: readonly BarSegment[]; lane: number | null } {
  const own = bars.find(({ item }) => isDraft(item))
  return own ? { bars: bars.filter((bar) => bar !== own), lane: own.lane } : { bars, lane: null }
}
