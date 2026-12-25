import type { Ref, RefObject } from 'react'
import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { VirtualLines, type LinesHandle } from '@/ui/VirtualLines'
import { cn } from '@/ui/cn'
import { EntryTile } from './EntryTile'
import type { EntryBinding } from './binding'
import { lineHeight, type Line } from './lines'
import type { Selection } from './selection'

export type LayoutProps = {
  entries: readonly FileEntry[]
  total: number
  folders: number
  lines: readonly Line[]
  columns: number
  width: number
  selection: Selection
  label: string
  bind: (entry: FileEntry) => EntryBinding
  kept: readonly number[]
  scroll: RefObject<HTMLElement | null>
  handle: Ref<LinesHandle>
  onWidth: (width: number) => void
}

const UNKNOWN = -1

export function EntryTiles({ entries, total, folders, lines, columns, width, selection, label, bind, kept, scroll, handle, onWidth }: LayoutProps) {
  const t = useT()
  const line = (at: number) => {
    const current = lines[at]
    if (!current) return null
    if (current.section) {
      return (
        <div role="row" aria-rowindex={at + 1}>
          <h2 role="columnheader" className="mb-2 h-6 text-xs font-medium text-muted-foreground">
            {t(current.section === 'folders' ? 'files.section.folders' : 'files.section.files')}
          </h2>
        </div>
      )
    }
    const lastOfFolders = current.from + current.count === folders
    return (
      <div role="row" aria-rowindex={at + 1} className={cn('grid gap-3', lastOfFolders ? 'pb-4' : 'pb-3')} style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}>
        {entries.slice(current.from, current.from + current.count).map((entry, column) => (
          <EntryTile key={entry.id} entry={entry} index={column} selected={selection.ids.has(entry.id)} active={selection.focus === entry.id} binding={bind(entry)} />
        ))}
      </div>
    )
  }
  return (
    <div role="grid" aria-label={label} aria-multiselectable="true" aria-rowcount={entries.length < total ? UNKNOWN : lines.length} aria-colcount={columns} aria-activedescendant={selection.focus === null ? undefined : `entry-${selection.focus}`} tabIndex={0} className="min-h-full p-4 outline-none">
      <VirtualLines ref={handle} scroll={scroll} count={lines.length} keyOf={(at) => lines[at]?.key ?? at} estimate={(at) => lineHeight(lines[at], folders, width, true)} kept={kept} onWidth={onWidth}>
        {line}
      </VirtualLines>
    </div>
  )
}
