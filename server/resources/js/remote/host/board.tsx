import * as v from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import { Board } from '@/ui/Board'
import { Dot } from '@/ui/kit/Dot'
import { moved } from '@/ui/boardMove'
import { MarkView } from './marks.tsx'
import { sends, useMoved, type NodeOf, type PartProps } from './part.ts'

type Card = NodeOf<'Board'>['props']['cards'][number]
type Marked = Card['marks']

export function BoardPart({ session, node }: PartProps<'Board'>) {
  const { label, columns, lanes, selected } = node.props
  const on = sends(session, node)
  const [cards, move] = useMoved<typeof node, Card>(session, node, {
    items: (held) => held.props.cards,
    order: ({ id, column, lane }) => [id, column, lane],
    apply: (held, detail) => (v.is(contract.Board.events.move, detail) ? moved(held, detail) : held),
  })
  const marks = (held: Marked) => held?.map((mark, index) => <MarkView key={index} session={session} mark={mark} links={false} />)
  return (
    <Board
      label={label}
      columns={columns}
      cards={cards}
      lanes={lanes}
      selected={selected}
      face={(card) => (
        <>
          {card.leading || card.trailing ? (
            <span className="flex min-h-5 items-center gap-2">
              {marks(card.leading)}
              <span className="ml-auto flex items-center gap-2">{marks(card.trailing)}</span>
            </span>
          ) : null}
          <span className="flex items-start gap-2">
            {card.signal ? (
              <span data-slot="card-signal" className="flex h-5 shrink-0 items-center">
                <Dot signal={card.signal} />
              </span>
            ) : null}
            <span className={card.struck ? 'font-medium wrap-anywhere text-muted-foreground line-through' : 'font-medium wrap-anywhere text-card-foreground'}>{card.title}</span>
          </span>
          {card.marks ? (
            <span data-slot="card-marks" className="flex min-h-5 items-center gap-2">
              <span className="flex min-w-0 flex-1 flex-wrap items-center gap-1">{marks(card.marks.filter((mark) => !mark.end))}</span>
              <span className="flex shrink-0 items-center gap-1 empty:hidden">{marks(card.marks.filter((mark) => mark.end))}</span>
            </span>
          ) : null}
          {card.meta ? <span className="text-xs text-muted-foreground">{card.meta}</span> : null}
        </>
      )}
      laneLead={(lane) => marks(lane.marks)}
      onOpen={on('open', (card: string) => card)}
      onAdd={on('add', (column: string) => column)}
      onQuickAdd={on('quickadd', (column: string, title: string) => ({ column, title }))}
      onMove={node.events.includes('move') ? move : undefined}
    />
  )
}
