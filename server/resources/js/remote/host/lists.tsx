import { useRef, type ReactNode } from 'react'
import { useEvenEnds } from '@/ui/useEvenLeads'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import * as v from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { DragList } from '@/ui/DragList'
import { Empty } from '@/ui/Empty'
import { List } from '@/ui/List'
import { Paging, usePageStart } from '@/ui/Paging'
import { Skeleton } from '@/ui/Skeleton'
import { TileList } from '@/ui/TileList'
import { movedRows, type ListMove } from '@/ui/listMove'
import { useDraft } from './draft.ts'
import { Tiled } from './tileItem.tsx'
import { RowEditing } from './rowMark.tsx'
import { useMoves } from './useMoves.ts'
import { pagesOf } from './pages.ts'
import { sends, type PartProps } from './part.ts'
import type { Session } from './session.ts'

const WAITING_ROWS = 3

type Props = PartProps<'List'> & { draw: (row: number | string) => ReactNode }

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

export function RemoteList(props: Props) {
  const t = useT()
  const pages = pagesOf(props.session, props.node, t)
  const start = usePageStart(pages?.from)
  if (!pages) return <Rows {...props} />
  return (
    <div ref={start} className="min-w-0">
      <Rows {...props} />
      <Paging {...pages} />
    </div>
  )
}

function Rows({ session, node, draw }: Props) {
  const { id, props, events, children: rows } = node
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
  const editing = { choices: props.choices, edit: listens('edit') ? (item: string, key: string, text: string) => session.emit(id, 'edit', { item, key, text }) : undefined }
  const holding = (content: ReactNode) => (
    <RowEditing value={editing}>
      <div ref={holderRef} className="contents">
        {content}
      </div>
    </RowEditing>
  )
  if (props.loading && held.length === 0) return <Skeleton rows={WAITING_ROWS} label={props.label ?? t('common.loading')} />
  if (props.tiles || (!listens('move') && !listens('add') && !props.selectable)) {
    if (held.length === 0) return props.empty ? <Empty layout="note" title={props.empty} /> : null
    if (props.tiles)
      return (
        <Tiled value>
          <RowEditing value={{ choices: props.choices }}>
            <TileList label={props.label} line={props.tiles === 'row'}>
              {held}
            </TileList>
          </RowEditing>
        </Tiled>
      )
    return holding(<List label={props.label}>{held}</List>)
  }
  const items = shown.flatMap((row) => itemOf(session, row) ?? [])
  return holding(
    <DragList
      group={`${session.plugin.id}:${group}`}
      listKey={listKey}
      label={props.label ?? ''}
      items={items}
      add={props.add}
      selection={props.selectable ? { selected, onChange: select } : undefined}
      onMove={listens('move') ? move : undefined}
      onAdd={sends(session, node)('add', (title: string) => title)}
    >
      <List plain label={props.label}>
        {held.length === 0 ? <li className="flex min-h-row items-center px-3 text-sm text-muted-foreground">{props.empty ?? t('plugin.list.empty')}</li> : held}
      </List>
    </DragList>,
  )
}
