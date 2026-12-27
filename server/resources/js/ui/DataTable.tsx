import { useRef, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { Link } from '@inertiajs/react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { ActionCell, ActionHead } from './ActionCell'
import { IconButton } from './Button'
import { fittingColumns, leastWidth, smallWidth } from './fittingColumns'
import { useElementSize } from './hooks/useElementSize'
import { useIsNarrowTable } from './hooks/useMediaQuery'
import { withRange } from './listMove'
import { RowCheck } from './RowCheck'
import { SortButton } from './StateButtons'
import { TableCell, TableHead, TableHeader, TableRow } from './Table'
import { cn } from './shadcn/utils'

export type DataColumn<R> = {
  key: string
  title: string
  grow?: boolean | 'small'
  hideOnNarrow?: boolean
  end?: boolean
  sort?: { direction: 'asc' | 'desc' | null; toggle: () => void }
  cell: (row: R, pressable: boolean) => ReactNode
  own?: (row: R) => boolean
  figures?: boolean
}

type Selection<R> = { selected: readonly string[]; onChange: (ids: string[]) => void; nameOf: (row: R) => string }
type Choose = (id: string, checked: boolean, ranged: boolean) => void
type Paging = { range: string; previous?: () => void; next?: () => void }

type Props<R extends { id: string }> = {
  label: string
  columns: readonly DataColumn<R>[]
  rows: readonly R[]
  struck?: (row: R) => boolean
  href?: (row: R) => string | undefined
  current?: string
  onPress?: (row: R) => void
  actions?: (row: R, narrow: boolean) => ReactNode
  narrowActions?: number
  selection?: Selection<R>
  paging?: Paging
  entry?: ReactNode
}

const ROW_HEIGHT = 36
const FIRST_VIEW = { width: 800, height: 600 }
const NARROW_SLOT = 32
const NARROW_PAD = 16
const REVEAL = 'flex justify-end gap-1 [&>*]:transition-opacity can-hover:[&>:not([aria-pressed=true],[data-state=open])]:opacity-0 group-hover:[&>*]:opacity-100! group-focus-within:[&>*]:opacity-100! data-current:[&>*]:opacity-100!'
const WIDTH = { choose: 40, actions: 112 }
const HELD = 'sticky z-[1] bg-card group-hover:bg-sidebar group-data-[state=selected]:bg-selected'
const PRESS = 'inline-block max-w-full cursor-pointer align-middle truncate rounded-sm text-left text-foreground no-underline outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/40'

function Head<R extends { id: string }>({ columns, rows, actions, selection, narrow, actionsWidth, small }: Props<R> & { narrow: boolean; actionsWidth: number; small: number }) {
  const t = useT()
  const chosen = new Set(selection?.selected)
  const all = rows.length > 0 && rows.every((row) => chosen.has(row.id))
  return (
    <TableHeader className="sticky top-0 z-10 bg-background shadow-[0_1px_0_var(--color-border)]">
      <tr aria-rowindex={1}>
        {selection ? (
          <TableHead className="sticky left-0 z-[1] w-10 bg-background">
            <RowCheck label={t('plugin.table.selectAll')} checked={all || (chosen.size > 0 && 'indeterminate')} onChange={(checked) => selection.onChange(checked ? rows.map((row) => row.id) : [])} />
          </TableHead>
        ) : null}
        {columns.map((column, at) => (
          <TableHead
            key={column.key}
            style={column.grow === 'small' ? { width: small } : undefined}
            className={cn(column.grow ? undefined : column.figures ? 'w-24' : 'w-36', column.end && 'text-right', at === 0 && 'sticky z-[1] bg-background', at === 0 && (selection ? 'left-10' : 'left-0'))}
            aria-sort={column.sort?.direction ? (column.sort.direction === 'asc' ? 'ascending' : 'descending') : undefined}
          >
            {column.sort ? <SortButton end={column.end} label={column.title} direction={column.sort.direction} onClick={column.sort.toggle} /> : column.title}
          </TableHead>
        ))}
        {actions ? <ActionHead width={actionsWidth} narrow={narrow} label={t('plugin.table.actions')} /> : null}
      </tr>
    </TableHeader>
  )
}

function Line<R extends { id: string }>({ row, at, columns, struck, href, current, onPress, actions, selection, choose, narrow }: Props<R> & { row: R; at: number; choose: Choose; narrow: boolean }) {
  const t = useT()
  const link = href?.(row)
  const pressable = link !== undefined || onPress !== undefined
  const checked = selection?.selected.includes(row.id) ?? false
  const open = current === row.id
  const ranged = useRef(false)
  const content = (column: DataColumn<R>, first: boolean) => {
    const drawn = column.cell(row, first && pressable)
    if (!first || !pressable || column.own?.(row)) return drawn
    if (onPress)
      return (
        <button type="button" className={PRESS} onClick={() => onPress(row)}>
          {drawn}
        </button>
      )
    return (
      <Link href={link ?? ''} className={PRESS}>
        {drawn}
      </Link>
    )
  }
  return (
    <TableRow data-row={row.id} data-state={checked || open ? 'selected' : undefined} aria-current={open || undefined} aria-rowindex={at + 2} className={cn('group', struck?.(row) && 'text-muted-foreground line-through')}>
      {selection ? (
        <TableCell className={cn(HELD, 'left-0')}>
          <span className="contents" onClickCapture={(event) => (ranged.current = event.shiftKey)}>
            <RowCheck label={t('plugin.table.select', { name: selection.nameOf(row) })} checked={checked} onChange={(next) => choose(row.id, next, ranged.current)} />
          </span>
        </TableCell>
      ) : null}
      {columns.map((column, index) => (
        <TableCell key={column.key} className={cn('truncate', column.end && 'text-right tabular-nums', index === 0 && HELD, index === 0 && (selection ? 'left-10' : 'left-0'))}>
          {content(column, index === 0)}
        </TableCell>
      ))}
      {actions ? (
        <ActionCell className={narrow ? 'px-2' : undefined}>
          <span data-slot="row-actions" data-current={open || checked || undefined} className={narrow ? 'flex justify-end' : REVEAL}>
            {actions(row, narrow)}
          </span>
        </ActionCell>
      ) : null}
    </TableRow>
  )
}

function Pages({ range, previous, next }: Paging) {
  const t = useT()
  return (
    <div data-slot="table-paging" className="flex h-row shrink-0 items-center justify-end gap-1 border-t border-border px-2 text-xs text-muted-foreground tabular-nums group-data-round-action/shell:pr-18">
      <span className="mr-2">{range}</span>
      <IconButton small icon={ChevronLeftIcon} label={t('plugin.table.previous')} disabled={!previous} onClick={() => previous?.()} />
      <IconButton small icon={ChevronRightIcon} label={t('plugin.table.next')} disabled={!next} onClick={() => next?.()} />
    </div>
  )
}

const Gap = ({ height, span }: { height: number; span: number }) =>
  height > 0 ? (
    <tr aria-hidden>
      <td colSpan={span} style={{ height }} />
    </tr>
  ) : null

export function DataTable<R extends { id: string }>(props: Props<R>) {
  'use no memo'
  const { label, rows, actions, selection, paging, entry } = props
  const scroll = useRef<HTMLDivElement>(null)
  const narrow = useIsNarrowTable()
  const actionsWidth = narrow ? NARROW_PAD + NARROW_SLOT * (props.narrowActions ?? 1) : WIDTH.actions
  const extra = (selection ? WIDTH.choose : 0) + (actions ? actionsWidth : 0)
  const width = useElementSize(scroll).width
  const columns = fittingColumns(props.columns, width === 0 ? 0 : width - extra)
  const anchor = useRef<string | null>(null)
  const choose: Choose = (id, checked, ranged) => {
    if (!selection) return
    const ids = rows.map((row) => row.id)
    selection.onChange(withRange(ids, selection.selected, ranged ? anchor.current : null, id, checked))
    anchor.current = id
  }
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroll.current,
    getItemKey: (index) => rows[index]?.id ?? index,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
    initialRect: FIRST_VIEW,
  })
  const shown = virtualizer.getVirtualItems()
  const minWidth = leastWidth(columns) + extra
  const span = columns.length + (actions ? 1 : 0) + (selection ? 1 : 0)
  return (
    <div data-slot="data-table" className="flex min-w-0 flex-col overflow-hidden rounded-md border border-border bg-card">
      <div ref={scroll} className="scroll-thin max-h-[calc(100dvh-16rem)] min-h-0 overflow-auto">
        <table aria-label={label} aria-rowcount={rows.length + 1} className="w-full table-fixed border-collapse text-sm" style={{ minWidth }}>
          <Head {...props} columns={columns} narrow={narrow} actionsWidth={actionsWidth} small={smallWidth(columns, width - extra)} />
          <tbody>
            <Gap height={shown[0]?.start ?? 0} span={span} />
            {shown.map((item) => {
              const row = rows[item.index]
              return row ? <Line key={row.id} {...props} columns={columns} row={row} at={item.index} choose={choose} narrow={narrow} /> : null
            })}
            <Gap height={virtualizer.getTotalSize() - (shown.at(-1)?.end ?? 0)} span={span} />
          </tbody>
        </table>
      </div>
      {entry ? <div className="border-t border-border px-3">{entry}</div> : null}
      {paging ? <Pages {...paging} /> : null}
    </div>
  )
}
