import { useEffect, useEffectEvent, useRef, useState, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'
import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual'
import { dropIndex, withoutDragged, type BoardCard } from './boardMove'
import { HELD_BY_FINGER } from './drag'
import { useAutoScroll } from './hooks/useAutoScroll'
import { cardRows } from './cardRows'
import { cn } from './shadcn/utils'

type Props<C extends BoardCard> = {
  name: string
  cards: readonly C[]
  bounded: boolean
  face?: (card: C) => ReactNode
  selected?: string
  onOpen?: (card: string) => void
  help: string
  movable: boolean
  held: string | null
  targeted: boolean
  reveal: number | null
  active: number
  dragged: string | null
  onActive: (index: number) => void
  onKey: (event: KeyboardEvent<HTMLButtonElement>, card: C, index: number) => void
  onBlur: () => void
  onDragStart: (card: string) => void
  onDragEnd: () => void
  onDrop: (index: number) => void
}

const ESTIMATE = 58
const GAP = 8
const FIRST_VIEW = { width: 256, height: 600 }

export function BoardColumn<C extends BoardCard>({ name, cards, bounded, face, selected, onOpen, help, movable, held, targeted, reveal, active, dragged, onActive, onKey, onBlur, onDragStart, onDragEnd, onDrop }: Props<C>) {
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

  const showCard = useEffectEvent((index: number) => virtualizer.scrollToIndex(index))
  useEffect(() => {
    if (reveal !== null) showCard(reveal)
  }, [reveal])

  useAutoScroll(scroll, pointer, over && dragged !== null, () => 0, () => undefined)

  const drop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    setOver(false)
    const column = scroll.current ?? event.currentTarget
    const view = column.getBoundingClientRect()
    const rows = cardRows(column, dragged)
    onDrop(rows.length === 0 ? 0 : withoutDragged(dropIndex(rows, event.clientY, view), draggedAt))
  }

  return (
    <div
      data-slot="board-column"
      className={cn('flex w-64 shrink-0 flex-col rounded-md border border-transparent bg-sidebar p-1', targeted && 'border-ring')}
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
      <div ref={scroll} data-slot="board-scroll" className={cn('scroll-thin min-h-16 overflow-y-auto p-0.5', bounded && 'max-h-[calc(100dvh-16rem)]')}>
        <ul aria-label={name} className="relative m-0 list-none p-0" style={{ height: virtualizer.getTotalSize() }}>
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
                onDragStart={(event) => {
                  event.dataTransfer.effectAllowed = 'move'
                  event.dataTransfer.setData('text/plain', '')
                  onDragStart(card.id)
                }}
                onDragEnd={() => {
                  setOver(false)
                  onDragEnd()
                }}
                className={cn('absolute top-0 left-0 w-full', movable && `${HELD_BY_FINGER} data-carried:opacity-40`)}
                style={{ transform: `translateY(${item.start}px)` }}
              >
                <button
                  type="button"
                  data-focus={card.id}
                  tabIndex={item.index === stop ? 0 : -1}
                  aria-pressed={held === card.id}
                  aria-describedby={help}
                  aria-current={selected === card.id ? 'true' : undefined}
                  onClick={onOpen ? () => onOpen(card.id) : undefined}
                  onFocus={() => onActive(item.index)}
                  onKeyDown={(event) => onKey(event, card, item.index)}
                  onBlur={onBlur}
                  className={cn(
                    'flex w-full flex-col gap-2 rounded-md border border-border bg-card px-3 py-2.5 text-left text-sm text-foreground shadow-xs outline-none hover:border-input focus-visible:ring-2 focus-visible:ring-ring/40',
                    movable || onOpen ? 'cursor-pointer' : 'cursor-default',
                    selected === card.id && 'border-ring hover:border-ring',
                    held === card.id && 'border-ring bg-selected',
                  )}
                >
                  {face ? (
                    face(card)
                  ) : (
                    <>
                      <span>{card.title}</span>
                      {card.meta ? <span className="text-xs text-muted-foreground">{card.meta}</span> : null}
                    </>
                  )}
                </button>
              </li>
            )
          })}
        </ul>
      </div>
    </div>
  )
}
