import { useRef, useState, type DragEvent, type KeyboardEvent } from 'react'
import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual'
import { dropIndex, withoutDragged, type BoardCard, type BoardColumn as Column } from './boardMove'
import { useAutoScroll } from './hooks/useAutoScroll'
import { cardRows, useBoardFocus, useBoardReveal } from './hooks/boardColumn'
import { cn } from './shadcn/utils'

type Props = {
  column: Column
  cards: readonly BoardCard[]
  help: string
  movable: boolean
  held: string | null
  targeted: boolean
  reveal: number | null
  active: number
  focus: string | null
  dragged: string | null
  onFocused: () => void
  onActive: (index: number) => void
  onKey: (event: KeyboardEvent<HTMLButtonElement>, card: BoardCard, index: number) => void
  onBlur: () => void
  onDragStart: (card: string) => (event: DragEvent) => void
  onDragEnd: () => void
  onDrop: (index: number) => void
}

const ESTIMATE = 58
const GAP = 8
const FIRST_VIEW = { width: 256, height: 600 }

export function BoardColumn({ column, cards, help, movable, held, targeted, reveal, active, focus, dragged, onFocused, onActive, onKey, onBlur, onDragStart, onDragEnd, onDrop }: Props) {
  'use no memo'
  const scroll = useRef<HTMLDivElement>(null)
  const pointer = useRef(0)
  const [over, setOver] = useState(false)
  const draggedAt = dragged === null ? -1 : cards.findIndex((card) => card.id === dragged)
  const stop = Math.min(active, cards.length - 1)
  const virtualizer = useVirtualizer({
    count: cards.length,
    getScrollElement: () => scroll.current,
    getItemKey: (index) => cards[index]?.id ?? index,
    estimateSize: () => ESTIMATE,
    gap: GAP,
    overscan: 6,
    initialRect: FIRST_VIEW,
    rangeExtractor: (range) => [...new Set([...defaultRangeExtractor(range), stop, draggedAt])].filter((index) => index >= 0 && index < cards.length).sort((a, b) => a - b),
  })

  useBoardFocus(scroll, focus, onFocused)
  useBoardReveal(reveal, (index) => virtualizer.scrollToIndex(index))

  useAutoScroll(scroll, pointer, over && dragged !== null, () => 0, () => undefined)

  const drop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    setOver(false)
    const view = event.currentTarget.getBoundingClientRect()
    const rows = cardRows(event.currentTarget, dragged)
    onDrop(rows.length === 0 ? 0 : withoutDragged(dropIndex(rows, event.clientY, view), draggedAt))
  }

  return (
    <div className={cn('flex w-64 shrink-0 flex-col gap-2 rounded-md border border-border bg-sidebar p-2', targeted && 'border-ring')}>
      <h3 className="px-1 text-xs font-semibold text-muted-foreground">
        {column.title} <span className="tabular-nums">{cards.length}</span>
      </h3>
      <div
        ref={scroll}
        data-slot="board-scroll"
        className="scroll-thin max-h-[calc(100dvh-16rem)] min-h-16 overflow-y-auto p-0.5"
        onDragEnter={(event) => event.preventDefault()}
        onDragOver={(event) => {
          event.preventDefault()
          pointer.current = event.clientY
          setOver(true)
        }}
        onDragLeave={(event) => {
          if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) setOver(false)
        }}
        onDrop={drop}
      >
        <ul aria-label={column.title} className="relative m-0 list-none p-0" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const card = cards[item.index]
            if (!card) return null
            return (
              <li
                key={card.id}
                ref={virtualizer.measureElement}
                data-index={item.index}
                data-card={card.id}
                aria-posinset={item.index + 1}
                aria-setsize={cards.length}
                draggable={movable}
                onDragStart={onDragStart(card.id)}
                onDragEnd={() => {
                  setOver(false)
                  onDragEnd()
                }}
                className="absolute top-0 left-0 w-full"
                style={{ transform: `translateY(${item.start}px)` }}
              >
                <button
                  type="button"
                  tabIndex={item.index === stop ? 0 : -1}
                  aria-pressed={held === card.id}
                  aria-describedby={help}
                  onFocus={() => onActive(item.index)}
                  onKeyDown={(event) => onKey(event, card, item.index)}
                  onBlur={onBlur}
                  className={cn('flex w-full cursor-grab flex-col rounded-md border border-border bg-card px-3 py-2 text-left text-sm text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/40', held === card.id && 'border-ring bg-selected')}
                >
                  <span>{card.title}</span>
                  {card.meta ? <span className="text-xs text-muted-foreground">{card.meta}</span> : null}
                </button>
              </li>
            )
          })}
        </ul>
      </div>
    </div>
  )
}
