import type { Virtualizer } from '@tanstack/react-virtual'

const MOVABLE = 'divider:'
const SETTLING_MS = 500

export const movable = (key: string): string => `${MOVABLE}${key}`

type FeedVirtualizer = Virtualizer<HTMLDivElement, HTMLDivElement>

export function anchorOnContent(virtualizer: FeedVirtualizer): void {
  const itemAt = virtualizer.getVirtualItemForOffset
  let anchor: { key: string; since: number } | null = null

  const contentAfter = (index: number) => {
    let next = index
    while (String(virtualizer.measurementsCache[next]?.key).startsWith(MOVABLE)) next += 1
    return virtualizer.measurementsCache[next]
  }

  virtualizer.getVirtualItemForOffset = (offset) => {
    const at = itemAt(offset)
    const top = at && contentAfter(at.index)
    const kept = (top && contentAfter(top.index + 1)) ?? top ?? at
    anchor = kept ? { key: String(kept.key), since: performance.now() } : null
    return kept
  }

  const aboveAnchor = (index: number, offset: number): boolean => {
    if (anchor === null || performance.now() - anchor.since > SETTLING_MS) return false
    const { key } = anchor
    const kept = virtualizer.measurementsCache.find((item) => item.key === key)
    return kept !== undefined && index < kept.index && kept.start < offset + (virtualizer.scrollRect?.height ?? 0)
  }

  virtualizer.shouldAdjustScrollPositionOnItemSizeChange = (item) => {
    const offset = virtualizer.scrollOffset ?? 0
    const measured = virtualizer.itemSizeCache.has(item.key)
    const above = measured ? item.end <= offset && virtualizer.scrollDirection !== 'backward' : item.start < offset
    return above || aboveAnchor(item.index, offset)
  }
}
