import { useRef, type ReactNode } from 'react'
import { useEvenEnds } from '@/ui/hooks/useEvenLeads'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import * as v from 'valibot'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { DragList } from '@/ui/DragList'
import { Empty } from '@/ui/Empty'
import { List } from '@/ui/List'
import { movedRows, type ListMove } from '@/ui/listMove'
import { useDraft } from './draft.ts'
import { useMoves } from './useMoves.ts'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'List'>; events: readonly string[]; rows: readonly (number | string)[]; draw: (row: number | string) => ReactNode }

function nodeOf(session: Session, row: number | string) {
  return typeof row === 'string' ? undefined : session.node(row)
}

function itemOf(session: Session, row: number | string): string | undefined {
  const node = nodeOf(session, row)
  return node?.type === 'ListItem' ? node.props.id : undefined
}

function listNodes(session: Session, group: string) {
  return [...session.state().tree.nodes.values()].flatMap((node) => (node.type === 'List' && (node.props.group ?? node.props.id) === group ? [node] : []))
}

function orderOf(session: Session, group: string): string {
  return JSON.stringify(listNodes(session, group).map((node) => [node.props.id, node.children.map((row) => itemOf(session, row))]))
}

function shownRows(session: Session, group: string, listKey: string, rows: readonly (number | string)[], moves: readonly ListMove[]) {
  if (moves.length === 0) return rows
  const all = new Map(listNodes(session, group).flatMap((node) => node.children.map((row) => [itemOf(session, row), row] as const)))
  return movedRows(rows, listKey, moves, (row) => itemOf(session, row), (item) => all.get(item))
}

export function RemoteList({ session, id, props, events, rows, draw }: Props) {
  const t = useT()
  const phone = useIsPhone()
  const listens = (name: string) => events.includes(name)
  const [selected, select] = useDraft<string[]>(session, id, props.selected ?? [], listens('select'), 'select')
  const listKey = props.id ?? String(id)
  const group = props.group ?? listKey
  const [sent, move] = useMoves(session, id, `list:${group}`, () => orderOf(session, group))
  const moves = sent.filter((detail) => v.is(contract.List.events.move, detail))
  const shown = shownRows(session, group, listKey, rows, moves)
  const held = shown.map((row) => (nodeOf(session, row)?.type === 'ListItem' ? draw(row) : <li key={row}>{draw(row)}</li>))
  const holderRef = useRef<HTMLDivElement>(null)
  useEvenEnds(holderRef, props.aligned === true && !phone)
  const holding = (content: ReactNode) => (
    <div ref={holderRef} className="contents">
      {content}
    </div>
  )
  if (!listens('move') && !listens('add') && !props.selectable) {
    if (held.length === 0) return props.empty ? <Empty layout="note" title={props.empty} /> : null
    return holding(<List label={props.label}>{held}</List>)
  }
  const items = shown.flatMap((row) => itemOf(session, row) ?? [])
  return holding(
    <DragList
      group={`${session.plugin.id}:${group}`}
      listKey={listKey}
      label={props.label ?? ''}
      items={items}
      labels={{
        select: (title) => t('plugin.table.select', { name: title }),
        more: (title) => t('plugin.list.more', { title }),
        up: t('plugin.list.up'),
        down: t('plugin.list.down'),
        moveTo: (list) => t('plugin.list.moveTo', { list }),
        add: props.add ?? t('plugin.list.add'),
      }}
      selection={props.selectable ? { selected, onChange: select } : undefined}
      onMove={listens('move') ? move : undefined}
      onAdd={listens('add') ? (title) => void session.emit(id, 'add', title) : undefined}
    >
      <List plain label={props.label}>
        {held.length === 0 ? <li className="flex min-h-row items-center px-3 text-sm text-muted-foreground">{props.empty ?? t('plugin.list.empty')}</li> : held}
      </List>
    </DragList>,
  )
}
