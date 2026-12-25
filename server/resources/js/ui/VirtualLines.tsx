import { useImperativeHandle, useRef, type ReactNode, type Ref, type RefObject } from 'react'
import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual'
import { useListPlace } from './hooks/useListPlace'

export type LinesHandle = {
  reveal: (line: number) => void
  between: (top: number, bottom: number) => number[]
}

type Props = {
  ref: Ref<LinesHandle>
  scroll: RefObject<HTMLElement | null>
  count: number
  keyOf: (line: number) => string | number
  estimate: (line: number) => number
  kept: readonly number[]
  onWidth: (width: number) => void
  children: (line: number) => ReactNode
}

const FIRST_VIEW = { width: 800, height: 600 }
const OVERSCAN = 6

export function VirtualLines({ ref, scroll, count, keyOf, estimate, kept, onWidth, children }: Props) {
  'use no memo'
  const list = useRef<HTMLDivElement>(null)
  const margin = useListPlace(list, onWidth)
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroll.current,
    getItemKey: keyOf,
    estimateSize: estimate,
    overscan: OVERSCAN,
    initialRect: FIRST_VIEW,
    scrollMargin: margin,
    scrollPaddingStart: margin,
    rangeExtractor: (range) => [...new Set([...defaultRangeExtractor(range), ...kept])].filter((line) => line >= 0 && line < count).sort((a, b) => a - b),
  })

  useImperativeHandle(ref, () => ({
    reveal: (line) => virtualizer.scrollToIndex(line),
    between: (top, bottom) => {
      const end = margin + virtualizer.getTotalSize()
      const first = virtualizer.getVirtualItemForOffset(Math.max(top, margin))?.index
      const last = virtualizer.getVirtualItemForOffset(bottom)?.index
      if (first === undefined || last === undefined || bottom < margin || top > end) return []
      return Array.from({ length: last - first + 1 }, (_, at) => first + at)
    },
  }))

  return (
    <div ref={list} role="presentation" className="relative" style={{ height: virtualizer.getTotalSize() }}>
      {virtualizer.getVirtualItems().map((item) => (
        <div key={item.key} ref={virtualizer.measureElement} data-index={item.index} role="presentation" className="absolute inset-x-0 top-0" style={{ transform: `translateY(${item.start - margin}px)` }}>
          {children(item.index)}
        </div>
      ))}
    </div>
  )
}
