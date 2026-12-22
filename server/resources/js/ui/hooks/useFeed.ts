import { useEffect, useEffectEvent, useRef, useState, type FocusEvent, type KeyboardEvent, type RefObject } from 'react'
import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual'
import { later } from '../timers'
import { anchorOnContent } from './feedAnchor'

const ESTIMATE_PX = 40
const FIRST_VIEW_PX = 900
const NEAR_END_PX = 80
const OVERSCAN = 6
const SETTLE_MS = 150
const PAGE_SHARE = 0.875
type Options = {
  ref: RefObject<HTMLDivElement | null>
  keys: readonly string[]
  stick: boolean
  lead: number
  mark: string | null
  target: { key: string; turn: number } | null
  onSeen: ((index: number) => void) | null
}

export type FeedRow = { index: number; key: string; top: number }

export type FeedView = {
  rows: FeedRow[]
  height: number
  atEnd: boolean
  markAbove: boolean
  measure: (element: HTMLDivElement | null) => void
  hold: (event: FocusEvent<HTMLElement>) => void
  reveal: (key: string) => void
  page: (event: KeyboardEvent<HTMLElement>) => void
}

export function useFeed({ ref, keys, stick, lead, mark, target, onSeen }: Options): FeedView {
  'use no memo'
  const [held, setHeld] = useState<string | null>(null)
  const heldAt = held === null ? -1 : keys.indexOf(held)
  const virtualizer = useVirtualizer<HTMLDivElement, HTMLDivElement>({
    count: keys.length,
    getScrollElement: () => ref.current,
    getItemKey: (index) => keys[index] ?? index,
    estimateSize: () => ESTIMATE_PX,
    initialRect: { width: 0, height: FIRST_VIEW_PX },
    initialOffset: () => (stick ? Math.max(0, lead + keys.length * ESTIMATE_PX - FIRST_VIEW_PX) : 0),
    paddingStart: lead,
    overscan: OVERSCAN,
    anchorTo: 'end',
    followOnAppend: stick,
    scrollEndThreshold: stick ? NEAR_END_PX : 0,
    rangeExtractor: (range) => {
      const shown = defaultRangeExtractor(range)
      return heldAt < 0 || shown.includes(heldAt) ? shown : [...shown, heldAt].sort((a, b) => a - b)
    },
  })

  const anchor = useEffectEvent(() => anchorOnContent(virtualizer))
  useEffect(() => anchor(), [])

  const keepEnd = useEffectEvent((element: HTMLDivElement, shrunk: number) => {
    const away = element.scrollHeight - element.clientHeight - element.scrollTop
    if (stick && away - shrunk <= NEAR_END_PX) virtualizer.scrollToEnd()
  })
  useEffect(() => {
    const element = ref.current
    if (!element) return
    let before = element.clientHeight
    const observer = new ResizeObserver(() => {
      const height = element.clientHeight
      if (height === 0 || height === before) return
      keepEnd(element, Math.max(0, before - height))
      before = height
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [ref])

  const toEnd = useEffectEvent(() => (stick ? virtualizer.scrollToEnd() : undefined))
  useEffect(() => toEnd(), [])

  const reached = useRef<number | null>(null)
  const wanted = target ? keys.indexOf(target.key) : -1
  const turn = target?.turn ?? null
  const goTo = useEffectEvent((index: number) => virtualizer.scrollToIndex(index, { align: 'center' }))
  useEffect(() => {
    if (wanted < 0 || reached.current === turn) return
    reached.current = turn
    goTo(wanted)
  }, [wanted, turn])

  const range = virtualizer.range
  const last = range && (virtualizer.scrollRect?.height ?? 0) > 0 ? range.endIndex : -1
  const lastKey = keys[last] ?? null
  const seen = useRef<string | null>(null)
  const report = useEffectEvent(() => {
    if (document.visibilityState !== 'visible' || lastKey === null) return
    if (seen.current !== null && keys.indexOf(seen.current) >= last) return
    seen.current = lastKey
    onSeen?.(last)
  })
  useEffect(() => later(() => report(), SETTLE_MS), [lastKey])
  useEffect(() => {
    const check = () => report()
    document.addEventListener('visibilitychange', check)
    return () => document.removeEventListener('visibilitychange', check)
  }, [])

  const markAt = mark === null ? -1 : keys.indexOf(mark)
  return {
    rows: virtualizer.getVirtualItems().map((item) => ({ index: item.index, key: String(item.key), top: item.start })),
    height: virtualizer.getTotalSize(),
    atEnd: ref.current === null || virtualizer.isAtEnd(NEAR_END_PX),
    markAbove: markAt >= 0 && range !== null && markAt < range.startIndex,
    measure: virtualizer.measureElement,
    hold: (event) => setHeld(event.currentTarget.dataset.row ?? null),
    reveal: (key) => {
      const index = keys.indexOf(key)
      if (index >= 0) virtualizer.scrollToIndex(index, { align: 'center' })
    },
    page: (event) => {
      const inside = event.target instanceof Node && event.currentTarget.contains(event.target)
      if (!inside || event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return
      const step = event.currentTarget.clientHeight * PAGE_SHARE
      const moves: Record<string, () => void> = {
        Home: () => virtualizer.scrollToOffset(0),
        End: () => virtualizer.scrollToEnd(),
        PageUp: () => virtualizer.scrollBy(-step),
        PageDown: () => virtualizer.scrollBy(step),
      }
      const move = moves[event.key]
      if (!move) return
      event.preventDefault()
      move()
    },
  }
}
