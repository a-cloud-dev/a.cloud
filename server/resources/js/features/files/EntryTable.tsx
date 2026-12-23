import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { SortButton } from '@/ui/StateButtons'
import { cn } from '@/ui/cn'
import { CELL, COLUMNS, EntryRow } from './EntryRow'
import type { EntryBinding } from './binding'
import type { Selection } from './selection'
import type { SortKey, Sorting } from './viewState'

type Props = {
  entries: readonly FileEntry[]
  sorting: Sorting
  selection: Selection
  label: string
  bind: (entry: FileEntry) => EntryBinding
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

export function EntryTable({ entries, sorting, selection, label, bind, onSort }: Props) {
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
      {entries.map((entry, index) => (
        <EntryRow key={entry.id} entry={entry} index={index} selected={selection.ids.has(entry.id)} active={selection.focus === entry.id} binding={bind(entry)} />
      ))}
    </div>
  )
}
