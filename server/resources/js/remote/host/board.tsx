import * as v from 'valibot'
import type { TreeNode } from '@a-cloud/ui/check'
import { contract } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Board } from '@/ui/Board'
import { Dot } from '@/ui/kit/Dot'
import { moved } from '@/ui/boardMove'
import { useMoves } from './useMoves.ts'
import { MarkView } from './marks.tsx'
import type { Session } from './session.ts'

type Node = Extract<TreeNode, { type: 'Board' }>
type Card = Node['props']['cards'][number]
type Marked = Card['marks']

export function BoardPart({ session, node }: { session: Session; node: Node }) {
  const t = useT()
  const { label, columns, cards, lanes, selected } = node.props
  const listens = (name: string) => node.events.includes(name)
  const order = () => {
    const now = session.node(node.id)
    return JSON.stringify(now?.type === 'Board' ? now.props.cards.map((card) => [card.id, card.column, card.lane]) : [])
  }
  const [sent, move] = useMoves(session, node.id, `board:${node.id}`, order)
  const moves = sent.filter((detail) => v.is(contract.Board.events.move, detail))
  const marks = (held: Marked) => held?.map((mark, index) => <MarkView key={index} session={session} mark={mark} links={false} />)
  return (
    <Board
      label={label}
      help={t('plugin.board.help')}
      announce={(card, column, position) => t('plugin.board.target', { card, column, position })}
      columns={columns}
      cards={moves.reduce<readonly Card[]>((held, move) => moved(held, move), cards)}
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
          {card.marks ? <span className="flex min-h-5 flex-wrap items-center gap-1">{marks(card.marks)}</span> : null}
          {card.meta ? <span className="text-xs text-muted-foreground">{card.meta}</span> : null}
        </>
      )}
      laneLead={(lane) => marks(lane.marks)}
      onOpen={listens('open') ? (card) => void session.emit(node.id, 'open', card) : undefined}
      onAdd={listens('add') ? (column) => void session.emit(node.id, 'add', column) : undefined}
      onQuickAdd={listens('quickAdd') ? (column, title) => void session.emit(node.id, 'quickAdd', { column, title }) : undefined}
      onMove={listens('move') ? move : undefined}
    />
  )
}
