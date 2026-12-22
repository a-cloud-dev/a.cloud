import { useId, useState, type KeyboardEvent } from 'react'
import { BoardColumn as Column } from './BoardColumn'
import { moved, steer, type BoardCard, type BoardColumn, type BoardMove } from './boardMove'
import { useCardDrag } from './hooks/cardDrag'

type Props = {
  label: string
  help: string
  announce: (card: string, column: string, position: number) => string
  columns: readonly BoardColumn[]
  cards: readonly BoardCard[]
  onMove?: (move: BoardMove) => void
}

type State = {
  local: { base: readonly BoardCard[]; cards: readonly BoardCard[] } | null
  held: BoardMove | null
  active: Readonly<Record<string, number>>
  focus: string | null
}

function byColumn(cards: readonly BoardCard[]): ReadonlyMap<string, readonly BoardCard[]> {
  const groups = new Map<string, BoardCard[]>()
  for (const card of cards) {
    const group = groups.get(card.column)
    if (group) group.push(card)
    else groups.set(card.column, [card])
  }
  return groups
}

export function Board({ label, help, announce, columns, cards, onMove }: Props) {
  const [{ local, held, active, focus }, setState] = useState<State>({ local: null, held: null, active: {}, focus: null })
  const drag = useCardDrag<string>()
  const helpId = useId()
  const shown = local?.base === cards ? local.cards : cards
  const grouped = byColumn(shown)

  const patch = (change: Partial<State>) => setState((before) => ({ ...before, ...change }))
  const activate = (column: string, index: number) => setState((before) => (before.active[column] === index ? before : { ...before, active: { ...before.active, [column]: index } }))

  const move = (next: BoardMove, follow: boolean) => {
    if (!onMove) return
    setState((before) => ({
      held: null,
      local: { base: cards, cards: moved(shown, next) },
      active: follow ? { ...before.active, [next.column]: next.index } : before.active,
      focus: follow ? next.card : null,
    }))
    onMove(next)
  }

  const key = (event: KeyboardEvent<HTMLButtonElement>, card: BoardCard, index: number) => {
    const picking = event.key === ' ' || event.key === 'Enter'
    if (!held) {
      const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0
      const own = grouped.get(card.column) ?? []
      const next = own[index + step]
      if (picking && onMove) patch({ held: { card: card.id, column: card.column, index } })
      else if (step !== 0 && next) patch({ focus: next.id, active: { ...active, [card.column]: index + step } })
      else if (step === 0) return
    } else if (picking) move(held, true)
    else if (event.key === 'Escape') patch({ held: null })
    else if (event.key.startsWith('Arrow')) patch({ held: steer(columns, shown, held, event.key) })
    else return
    event.preventDefault()
  }

  const target = held ? columns.find((column) => column.id === held.column) : undefined
  const holding = held ? shown.find((card) => card.id === held.card) : undefined

  return (
    <section data-slot="board" aria-label={label} className="flex min-w-0 flex-col gap-2">
      <p className="sr-only" id={helpId}>
        {help}
      </p>
      <p role="status" className="min-h-4 text-xs text-muted-foreground">
        {held && target && holding ? announce(holding.title, target.title, held.index + 1) : ''}
      </p>
      <div className="scroll-thin flex min-w-0 items-start gap-3 overflow-x-auto pb-2">
        {columns.map((column) => (
          <Column
            key={column.id}
            column={column}
            cards={grouped.get(column.id) ?? []}
            help={helpId}
            movable={onMove !== undefined}
            held={held?.card ?? null}
            targeted={held?.column === column.id}
            reveal={held?.column === column.id ? held.index : null}
            active={active[column.id] ?? 0}
            focus={focus}
            dragged={drag.dragged}
            onFocused={() => patch({ focus: null })}
            onActive={(index) => activate(column.id, index)}
            onKey={key}
            onBlur={() => patch({ held: null })}
            onDragStart={drag.start}
            onDragEnd={drag.end}
            onDrop={(index) => {
              if (drag.dragged !== null) move({ card: drag.dragged, column: column.id, index }, false)
              drag.end()
            }}
          />
        ))}
      </div>
    </section>
  )
}
