import type { PropsOf } from '@a-cloud/ui/contract'
import type { Mark } from '@a-cloud/ui/marks'
import { useT } from '@/i18n'
import { CommitInput } from '@/ui/CommitInput'
import { DataTable, type DataColumn } from '@/ui/DataTable'
import { Empty } from '@/ui/Empty'
import { IconButton } from '@/ui/Button'
import { Menu } from '@/ui/Menu'
import { focusCellInColumn } from '@/ui/hooks/focusCell'
import { QuickEntry } from '@/ui/QuickEntry'
import { Row, Stack } from '@/ui/Stack'
import { Text } from '@/ui/Text'
import { EllipsisVerticalIcon } from 'lucide-react'
import { ActionButton, rowActions } from './actions.tsx'
import { useDraft, useSent } from './draft.ts'
import { isSaid, MarkView, Marks, textsOf } from './marks.tsx'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'Table'>; events: readonly string[] }
type Line = PropsOf<'Table'>['rows'][number]
type Cell = Line['cells'][number]

const words = (cell: Cell | undefined): string => {
  if (cell === undefined) return ''
  if (typeof cell === 'string') return cell
  if ('below' in cell || 'edit' in cell) return cell.text
  if (Array.isArray(cell)) return spoken(cell)
  if (cell.kind === 'text') return cell.text
  if (cell.kind === 'date') return String(cell.value)
  return cell.kind === 'avatar' ? (cell.name ?? cell.label ?? '') : cell.label
}

const spoken = (marks: readonly Mark[]): string =>
  marks
    .filter((mark) => mark.kind !== 'avatar' || !isSaid(mark.name ?? mark.label, textsOf(marks)))
    .map((mark) => words(mark))
    .join(' ')

type Typed = { label: string; end: boolean; commit?: (text: string) => number }

function TypedCell({ session, text, label, end, commit }: Typed & { session: Session; text: string; commit: (text: string) => number }) {
  const [value, change] = useSent(session, text, commit, 'committed')
  return (
    <span className="-mx-2.25 block">
      <CommitInput label={label} value={value} onCommit={change} onEnter={focusCellInColumn} align={end ? 'right' : 'left'} className="text-sm pointer-coarse:text-base [&_input]:text-ellipsis" />
    </span>
  )
}

function CellView({ session, cell, links, typed }: { session: Session; cell: Cell | undefined; links: boolean; typed: Typed }) {
  if (cell === undefined || typeof cell === 'string') return cell ?? null
  if ('edit' in cell) return typed.commit ? <TypedCell session={session} text={cell.text} {...typed} commit={typed.commit} /> : cell.text
  if ('below' in cell)
    return (
      <Stack gap={0}>
        <Text truncate>{cell.text}</Text>
        <Text size="small" tone="muted" truncate>
          {cell.below}
        </Text>
      </Stack>
    )
  if (!Array.isArray(cell)) return <MarkView session={session} mark={cell} links={links} cell />
  return (
    <Row gap={1} align="start">
      <Marks session={session} marks={cell} links={links} truncate cell />
    </Row>
  )
}

const isEditing = (cell: Cell | undefined, events: readonly string[]) => typeof cell === 'object' && 'edit' in cell && events.includes('edit')

function columnsFor({ session, id, props, events }: Props): DataColumn<Line>[] {
  const sorts = events.includes('sort')
  return props.columns.map((column, at) => {
    const active = props.sort?.column === column.key
    return {
      key: column.key,
      title: column.title,
      hideOnNarrow: column.hideOnNarrow,
      grow: column.grow,
      end: column.align === 'end',
      sort:
        column.sortable && sorts
          ? {
              direction: active ? (props.sort?.descending ? 'desc' : 'asc') : null,
              toggle: () => void session.emit(id, 'sort', { column: column.key, descending: active && !props.sort?.descending }),
            }
          : undefined,
      own: (line) => isEditing(line.cells[at], events),
      figures: column.align === 'end' && props.rows.some((line) => isEditing(line.cells[at], events)),
      cell: (line, pressable) => (
        <CellView
          session={session}
          cell={line.cells[at]}
          links={!pressable}
          typed={{
            label: `${column.title}, ${words(line.cells[0])}`,
            end: column.align === 'end',
            commit: events.includes('edit') ? (text) => session.emit(id, 'edit', { row: line.id, column: column.key, text }) : undefined,
          }}
        />
      ),
    }
  })
}

function rowButtons({ session, id, events }: Props, t: ReturnType<typeof useT>, line: Line, narrow: boolean) {
  const actions = line.actions ?? []
  const press = (action: string) => void session.emit(id, 'action', { row: line.id, action })
  const fold = rowActions({ label: t('plugin.row.actions', { title: words(line.cells[0]) }), actions, listens: events.includes('action'), send: press })
  if (narrow && fold.folded)
    return (
      <>
        {fold.kept}
        <Menu align="end" trigger={<IconButton small tip={false} icon={EllipsisVerticalIcon} label={fold.folded.label} />} entries={fold.folded.entries} />
      </>
    )
  return actions.map((action) => <ActionButton key={action.id} action={action} listens={events.includes('action')} onClick={() => press(action.id)} />)
}

function pagingFor({ session, id, props: { page }, events }: Props, t: ReturnType<typeof useT>) {
  if (!page) return undefined
  const listens = events.includes('page')
  return {
    range: t('plugin.table.range', { from: page.from, to: page.to, total: page.total }),
    previousLabel: t('plugin.table.previous'),
    nextLabel: t('plugin.table.next'),
    previous: page.from > 1 && listens ? () => void session.emit(id, 'page', 'previous') : undefined,
    next: page.to < page.total && listens ? () => void session.emit(id, 'page', 'next') : undefined,
  }
}

export function RemoteTable({ session, id, props, events }: Props) {
  const t = useT()
  const listens = (name: string) => events.includes(name)
  const [selected, select] = useDraft<string[]>(session, id, props.selected ?? [], listens('select'), 'select')

  const entry = props.adding && listens('add') ? <QuickEntry label={props.adding} onAdd={(title) => void session.emit(id, 'add', title)} /> : undefined

  if (props.rows.length === 0 && props.empty)
    return (
      <Stack gap={1}>
        <Empty layout="note" title={props.empty} />
        {entry}
      </Stack>
    )

  const columns = columnsFor({ session, id, props, events })
  const acting = props.rows.some((line) => line.actions?.length)

  return (
    <DataTable
      label={props.label}
      columns={columns}
      rows={props.rows}
      struck={(line) => line.struck === true}
      current={props.current}
      href={(line) => (line.to === undefined ? undefined : (session.link(line.to) ?? undefined))}
      onPress={listens('press') ? (line) => void session.emit(id, 'press', line.id) : undefined}
      actions={acting ? (line, narrow) => rowButtons({ session, id, props, events }, t, line, narrow) : undefined}
      actionsLabel={t('plugin.table.actions')}
      narrowActions={1 + Math.max(0, ...props.rows.map((line) => line.actions?.filter((action) => action.pressed).length ?? 0))}
      selection={
        props.selectable
          ? { selected, onChange: select, allLabel: t('plugin.table.selectAll'), rowLabel: (line) => t('plugin.table.select', { name: words(line.cells[0]) }) }
          : undefined
      }
      paging={pagingFor({ session, id, props, events }, t)}
      entry={entry}
    />
  )
}
