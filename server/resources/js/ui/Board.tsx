import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { PlusIcon } from 'lucide-react'
import { BoardColumn as Cell } from './BoardColumn'
import { cellOf, steer, type BoardCard, type BoardColumn, type BoardLane, type BoardMove } from './boardMove'
import { IconButton } from './Button'
import { Dot } from './kit/Dot'
import { useFingerDrag } from './drag'
import { useFocusKeys } from './focus'
import { vertical } from './keys'
import { QuickEntry } from './QuickEntry'
import { cn } from './shadcn/utils'

type Props<C extends BoardCard, L extends BoardLane> = {
  label: string
  columns: readonly BoardColumn[]
  cards: readonly C[]
  lanes?: readonly L[]
  face?: (card: C) => ReactNode
  laneLead?: (lane: L) => ReactNode
  selected?: string
  onOpen?: (card: string) => void
  onAdd?: (column: string) => void
  onQuickAdd?: (column: string, title: string) => void
  onMove?: (move: BoardMove) => void
}

type State = {
  held: BoardMove | null
  active: Readonly<Record<string, number>>
}

function grouped<C>(cards: readonly C[], keyOf: (card: C) => string): ReadonlyMap<string, readonly C[]> {
  const groups = new Map<string, C[]>()
  for (const card of cards) {
    const group = groups.get(keyOf(card))
    if (group) group.push(card)
    else groups.set(keyOf(card), [card])
  }
  return groups
}

function ColumnHead({ column, count, onAdd }: { column: BoardColumn; count: number; onAdd?: (column: string) => void }) {
  const over = column.limit !== undefined && count > column.limit
  return (
    <div data-slot="board-head" className="flex h-toolbar w-64 shrink-0 items-center gap-2 px-2">
      {column.signal ? <Dot signal={column.signal} /> : null}
      <h2 className="min-w-0 truncate text-xs font-semibold text-muted-foreground">{column.title}</h2>
      <span className={cn('text-xs tabular-nums', over ? 'text-destructive' : 'text-subtle')}>{column.limit === undefined ? count : `${count}/${column.limit}`}</span>
      {onAdd && column.add ? (
        <span className="ml-auto">
          <IconButton small icon={PlusIcon} label={column.add} onClick={() => onAdd(column.id)} />
        </span>
      ) : null}
    </div>
  )
}

function EntryLines({ columns, onAdd }: { columns: readonly BoardColumn[]; onAdd: (column: string, title: string) => void }) {
  return (
    <div className="flex w-max min-w-full gap-3 pt-1">
      {columns.map((column) => (
        <div key={column.id} className="w-64 shrink-0 px-2">
          {column.add ? <QuickEntry label={column.add} onAdd={(title) => onAdd(column.id, title)} /> : null}
        </div>
      ))}
    </div>
  )
}

export function Board<C extends BoardCard, L extends BoardLane>({ label, columns, cards, lanes, face, laneLead, selected, onOpen, onAdd, onQuickAdd, onMove }: Props<C, L>) {
  const t = useT()
  const [{ held, active }, setState] = useState<State>({ held: null, active: {} })
  const board = useRef<HTMLElement>(null)
  const { focus } = useFocusKeys(board)
  const [dragged, setDragged] = useState<string | null>(null)
  useFingerDrag(board)
  const helpId = useId()
  const laned = lanes !== undefined && lanes.length > 0
  const laneOf = (card: C) => (laned ? card.lane : undefined)
  const cells = grouped(cards, (card) => cellOf(card.column, laneOf(card)))
  const columnCounts = grouped(cards, (card) => card.column)

  const patch = (change: Partial<State>) => setState((before) => ({ ...before, ...change }))
  const activate = (cell: string, index: number) => setState((before) => (before.active[cell] === index ? before : { ...before, active: { ...before.active, [cell]: index } }))

  const move = (next: BoardMove, follow: boolean) => {
    if (!onMove) return
    setState((before) => ({
      held: null,
      active: follow ? { ...before.active, [cellOf(next.column, next.lane)]: next.index } : before.active,
    }))
    if (follow) focus(next.card)
    onMove(next)
  }

  const key = (event: KeyboardEvent<HTMLButtonElement>, card: C, index: number) => {
    if (event.key === 'Enter' && !held && onOpen) return
    const picking = event.key === ' ' || event.key === 'Enter'
    if (!held) {
      const step = vertical(event.key)
      const cell = cellOf(card.column, laneOf(card))
      const next = cells.get(cell)?.[index + step]
      if (picking && onMove) patch({ held: { card: card.id, column: card.column, lane: laneOf(card), index } })
      else if (step !== 0 && next) {
        activate(cell, index + step)
        focus(next.id)
      }
      else if (step === 0) return
    } else if (picking) move(held, true)
    else if (event.key === 'Escape') patch({ held: null })
    else if (event.key.startsWith('Arrow')) patch({ held: steer(columns, cards, held, event.key, lanes) })
    else return
    event.preventDefault()
  }

  const place = (column: BoardColumn, lane: BoardLane | undefined) => (lane ? `${column.title}, ${lane.title}` : column.title)
  const holding = held ? cards.find((card) => card.id === held.card) : undefined
  const target = held ? columns.find((column) => column.id === held.column) : undefined
  const targetLane = held ? lanes?.find((lane) => lane.id === held.lane) : undefined

  const row = (lane: L | undefined) => (
    <div className="flex w-max min-w-full items-stretch gap-3">
      {columns.map((column) => {
        const cell = cellOf(column.id, lane?.id)
        const here = held !== null && cellOf(held.column, held.lane) === cell
        return (
          <Cell
            key={column.id}
            name={place(column, lane)}
            cards={cells.get(cell) ?? []}
            bounded={!laned}
            face={face}
            selected={selected}
            onOpen={onOpen}
            help={helpId}
            movable={onMove !== undefined}
            held={held?.card ?? null}
            targeted={here}
            reveal={here ? held.index : null}
            active={active[cell] ?? 0}
            dragged={dragged}
            onActive={(index) => activate(cell, index)}
            onKey={key}
            onBlur={() => patch({ held: null })}
            onDragStart={setDragged}
            onDragEnd={() => setDragged(null)}
            onDrop={(index) => {
              if (dragged !== null) move({ card: dragged, column: column.id, lane: lane?.id, index }, false)
              setDragged(null)
            }}
          />
        )
      })}
    </div>
  )

  return (
    <section ref={board} data-slot="board" aria-label={label} className="flex min-w-0 flex-col">
      <p className="sr-only" id={helpId}>
        {t('plugin.board.help')}
      </p>
      <p role="status" className="sr-only">
        {holding && target && held ? t('plugin.board.target', { card: holding.title, column: place(target, targetLane), position: held.index + 1 }) : ''}
      </p>
      <div className="scroll-thin min-w-0 overflow-x-auto pb-2">
        <div className="flex w-max min-w-full gap-3">
          {columns.map((column) => (
            <ColumnHead key={column.id} column={column} count={columnCounts.get(column.id)?.length ?? 0} onAdd={onQuickAdd ? undefined : onAdd} />
          ))}
        </div>
        {laned ? (
          <div className="flex flex-col gap-4">
            {lanes.map((lane) => (
              <div key={lane.id} data-slot="board-lane" className="flex flex-col gap-2">
                <div className="sticky left-0 flex h-control w-max items-center gap-2">
                  {laneLead?.(lane)}
                  <h3 className="text-sm font-semibold">{lane.title}</h3>
                  <span className="text-sm text-subtle tabular-nums">{cards.filter((card) => card.lane === lane.id).length}</span>
                </div>
                {row(lane)}
              </div>
            ))}
          </div>
        ) : (
          row(undefined)
        )}
        {onQuickAdd ? <EntryLines columns={columns} onAdd={onQuickAdd} /> : null}
      </div>
    </section>
  )
}
