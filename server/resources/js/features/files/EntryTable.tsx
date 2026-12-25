import { useT } from '@/i18n'
import { SortButton } from '@/ui/StateButtons'
import { cn } from '@/ui/cn'
import { VirtualLines } from '@/ui/VirtualLines'
import { CELL, COLUMNS, EntryRow } from './EntryRow'
import type { LayoutProps } from './EntryTiles'
import { lineHeight } from './lines'
import type { SortKey, Sorting } from './viewState'

type Props = LayoutProps & {
  sorting: Sorting
  onSort: (key: SortKey) => void
}

function Heading({ sorting, name, label, className, onSort }: { sorting: Sorting; name: SortKey; label: string; className: string; onSort: (key: SortKey) => void }) {
  const active = sorting.key === name
  return (
    <div role="columnheader" aria-sort={active ? (sorting.dir === 'asc' ? 'ascending' : 'descending') : 'none'} className={cn(CELL, className)}>
      <SortButton end label={label} direction={active ? sorting.dir : null} onClick={() => onSort(name)} />
    </div>
  )
}

export function EntryTable({ entries, lines, sorting, selection, label, bind, kept, scroll, handle, onWidth, onSort }: Props) {
  const t = useT()
  return (
    <div role="grid" aria-label={label} aria-multiselectable="true" aria-rowcount={entries.length + 1} aria-activedescendant={selection.focus === null ? undefined : `entry-${selection.focus}`} tabIndex={0} className="@container min-h-full outline-none">
      <div role="row" aria-rowindex={1} className="sticky top-0 z-10 hidden h-row items-center border-b border-border bg-background @md:flex">
        <Heading sorting={sorting} name="name" label={t('files.col.name')} className="flex-1 pl-19" onSort={onSort} />
        <div role="columnheader" className={cn(CELL, COLUMNS.owner, 'text-xs font-medium text-muted-foreground')}>
          {t('files.col.owner')}
        </div>
        <Heading sorting={sorting} name="modified" label={t('files.col.modified')} className={COLUMNS.modified} onSort={onSort} />
        <Heading sorting={sorting} name="size" label={t('files.col.size')} className={COLUMNS.size} onSort={onSort} />
        <div role="columnheader" className={cn(CELL, COLUMNS.actions)} />
      </div>
      <VirtualLines ref={handle} scroll={scroll} count={lines.length} keyOf={(at) => lines[at]?.key ?? at} estimate={(at) => lineHeight(lines[at], 0, 0, false)} kept={kept} onWidth={onWidth}>
        {(at) => {
          const entry = entries[at]
          return entry ? <EntryRow entry={entry} index={at} selected={selection.ids.has(entry.id)} active={selection.focus === entry.id} binding={bind(entry)} /> : null
        }}
      </VirtualLines>
    </div>
  )
}
