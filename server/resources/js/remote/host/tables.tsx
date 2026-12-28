import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { CommitInput } from '@/ui/CommitInput'
import { DataTable, type DataColumn } from '@/ui/DataTable'
import { Empty } from '@/ui/Empty'
import { IconButton } from '@/ui/Button'
import { Menu } from '@/ui/Menu'
import { focusCellInColumn } from '@/ui/dom/focusCell'
import { QuickEntry } from '@/ui/QuickEntry'
import { Row, Stack } from '@/ui/Stack'
import { Text } from '@/ui/Text'
import { EllipsisVerticalIcon } from 'lucide-react'
import { ActionButton, rowActions } from './actions.tsx'
import { useDraft, useSent } from './draft.ts'
import { chosenWords, ChosenCellView, isChosen, type Choices } from './chosenCell.tsx'
import { MarkView, Marks, spokenIn } from './marks.tsx'
import { sends, type PartProps } from './part.ts'
import type { Session } from './session.ts'

type Props = PartProps<'Table'>
type Line = PropsOf<'Table'>['rows'][number]
type Cell = Line['cells'][number]

const words = (cell: Cell | undefined, choices?: Choices): string => {
  if (cell === undefined) return ''
  if (typeof cell === 'string') return cell
  if (isChosen(cell)) return chosenWords(cell, choices)
  if ('below' in cell || 'edit' in cell) return cell.text
  return Array.isArray(cell) ? spokenIn(cell) : spokenIn([cell])
}

const nameOf = (line: Line, columns: PropsOf<'Table'>['columns']): string => words(line.cells[0], columns[0]?.choices)

type Typed = { title: string; choices: Choices; label: string; end: boolean; commit?: (text: string) => number }

function TypedCell({ session, text, label, end, commit }: Pick<Typed, 'label' | 'end'> & { session: Session; text: string; commit: (text: string) => number }) {
  const [value, change] = useSent(session, text, commit, 'committed')
  return (
    <span className="-mx-2.25 block">
      <CommitInput label={label} value={value} onCommit={change} onEnter={focusCellInColumn} align={end ? 'right' : 'left'} className="text-sm pointer-coarse:text-base [&_input]:text-ellipsis" />
    </span>
  )
}

function CellView({ session, cell, links, typed }: { session: Session; cell: Cell | undefined; links: boolean; typed: Typed }) {
  if (cell === undefined || typeof cell === 'string') return cell ?? null
  if (isChosen(cell)) return <ChosenCellView session={session} cell={cell} {...typed} />
  if ('edit' in cell) return typed.commit ? <TypedCell session={session} text={cell.text} label={typed.label} end={typed.end} commit={typed.commit} /> : cell.text
  if ('below' in cell)
    return (
      <Stack gap={0}>
        <Text truncate>{cell.text}</Text>
        <Text size="small" tone="muted" truncate>
          {cell.below}
        </Text>
      </Stack>
    )
  if (!Array.isArray(cell)) return <MarkView session={session} mark={cell} links={links} truncate cell />
  return (
    <Row gap={1} align="start">
      <Marks session={session} marks={cell} links={links} truncate cell />
    </Row>
  )
}

const isEditing = (cell: Cell | undefined, events: readonly string[]) => typeof cell === 'object' && ('edit' in cell || isChosen(cell)) && events.includes('edit')

function columnsFor({ session, node: { id, props, events } }: Props): DataColumn<Line>[] {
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
      figures: column.align === 'end' && props.rows.some((line) => !isChosen(line.cells[at]) && isEditing(line.cells[at], events)),
      cell: (line, pressable) => (
        <CellView
          session={session}
          cell={line.cells[at]}
          links={!pressable}
          typed={{
            title: column.title,
            choices: column.choices,
            label: `${column.title}, ${nameOf(line, props.columns)}`,
            end: column.align === 'end',
            commit: events.includes('edit') ? (text) => session.emit(id, 'edit', { row: line.id, column: column.key, text }) : undefined,
          }}
        />
      ),
    }
  })
}

function rowButtons({ session, node: { id, props, events } }: Props, t: ReturnType<typeof useT>, line: Line, narrow: boolean) {
  const actions = line.actions ?? []
  const press = (action: string) => void session.emit(id, 'action', { row: line.id, action })
  const fold = rowActions({ label: t('plugin.row.actions', { title: nameOf(line, props.columns) }), actions, listens: events.includes('action'), send: press })
  if (fold.folded && (narrow || fold.folded.always))
    return (
      <>
        {fold.kept}
        <Menu align="end" trigger={<IconButton small tip={false} icon={EllipsisVerticalIcon} label={fold.folded.label} />} entries={fold.folded.entries} />
      </>
    )
  return actions.map((action) => <ActionButton key={action.id} action={action} listens={events.includes('action')} onClick={() => press(action.id)} />)
}

function pagingFor({ session, node }: Props, t: ReturnType<typeof useT>) {
  const { page } = node.props
  if (!page) return undefined
  const on = sends(session, node)
  return {
    range: t('plugin.table.range', { from: page.from, to: page.to, total: page.total }),
    previous: page.from > 1 ? on('page', () => 'previous') : undefined,
    next: page.to < page.total ? on('page', () => 'next') : undefined,
  }
}

export function RemoteTable({ session, node }: Props) {
  const { id, props, events } = node
  const on = sends(session, node)
  const t = useT()
  const [selected, select] = useDraft<string[]>(session, id, props.selected ?? [], events.includes('select'), 'select')

  const add = on('add', (title: string) => title)
  const entry = props.adding && add ? <QuickEntry label={props.adding} onAdd={add} /> : undefined

  if (props.rows.length === 0 && props.empty)
    return (
      <Stack gap={1}>
        <Empty layout="note" title={props.empty} />
        {entry}
      </Stack>
    )

  const columns = columnsFor({ session, node })
  const acting = props.rows.some((line) => line.actions?.length)

  return (
    <DataTable
      label={props.label}
      columns={columns}
      rows={props.rows}
      struck={(line) => line.struck === true}
      current={props.current}
      href={(line) => (line.to === undefined ? undefined : (session.link(line.to) ?? undefined))}
      onPress={on('press', (line: Line) => line.id)}
      actions={acting ? (line, narrow) => rowButtons({ session, node }, t, line, narrow) : undefined}
      narrowActions={1 + Math.max(0, ...props.rows.map((line) => line.actions?.filter((action) => action.pressed).length ?? 0))}
      selection={
        props.selectable
          ? { selected, onChange: select, nameOf: (line) => nameOf(line, props.columns) }
          : undefined
      }
      paging={pagingFor({ session, node }, t)}
      entry={entry}
    />
  )
}
