import { useRef, type KeyboardEvent, type ReactNode } from 'react'
import { InfiniteScroll } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { ContextMenu, type MenuEntry } from '@/ui/Menu'
import { beginEntryDrag, endEntryDrag, useDropTarget } from '@/ui/hooks/dnd'
import { COARSE_QUERY, useMediaQuery } from '@/ui/hooks/useMediaQuery'
import { useRevealEntry } from '@/ui/useRevealEntry'
import { useMarquee } from '@/ui/hooks/useMarquee'
import { entryIdsInBox, gridColumns } from '@/ui/dom/gridMeasure'
import { cn } from '@/ui/cn'
import { ROUND_ACTION_ROOM } from '@/ui/RoundAction'
import { EntryTable } from './EntryTable'
import { EntryTiles } from './EntryTiles'
import type { EntryBinding } from './binding'
import { isNavKey, nextIndex, nextTileIndex } from './gridNav'
import { normalizeRect } from './marquee'
import type { Selection, SelectionEvent } from './selection'
import type { SortKey, Sorting } from './viewState'

type Props = {
  entries: readonly FileEntry[]
  layout: 'list' | 'grid'
  paged: boolean
  canOpen: boolean
  sorting: Sorting
  selection: Selection
  canDropFiles: boolean
  canDropEntries: boolean
  label: string
  empty: ReactNode
  menu: MenuEntry[]
  onSort: (key: SortKey) => void
  onSelection: (event: SelectionEvent) => void
  onOpen: (entry: FileEntry) => void
  onShortcut: (event: KeyboardEvent) => void
  onFilesDropped: (transfer: DataTransfer, folder: FileEntry | null) => void
  onEntriesDropped: (ids: readonly number[], folder: FileEntry) => void
  entryMenu: (entry: FileEntry) => MenuEntry[]
  editorFor: (entry: FileEntry) => ReactNode
}

const VIM_KEYS: Record<string, string> = { j: 'ArrowDown', k: 'ArrowUp' }
const ROW_HEIGHT = 36
const TILE_ROW_HEIGHT = 200

export function BrowserSurface(props: Props) {
  const { entries, layout, selection, onSelection, onOpen } = props
  const t = useT()
  const scrollRef = useRef<HTMLDivElement>(null)
  const coarse = useMediaQuery(COARSE_QUERY)
  const isGrid = layout === 'grid'
  const folders = entries.filter((entry) => entry.isDir).length
  const ordered = entries.map((entry) => entry.id)
  const focusIndex = selection.focus === null ? -1 : ordered.indexOf(selection.focus)

  useRevealEntry(selection.focus)

  const marquee = useMarquee({
    onChange: (box) => {
      const container = scrollRef.current
      if (!container) return
      const rect = normalizeRect(box.from.x, box.from.y, box.to.x, box.to.y)
      onSelection({ type: 'marquee', ids: entryIdsInBox(container, rect), base: null })
    },
    onEnd: () => undefined,
    onClear: () => onSelection({ type: 'clear' }),
  })

  const onKeyDown = (event: KeyboardEvent) => {
    if (!(event.target instanceof Element) || !event.currentTarget.contains(event.target)) return
    const checkbox = event.target.closest('[role="checkbox"]')
    if (checkbox && (event.key === ' ' || event.key === 'Enter')) return
    if (!checkbox && event.target.closest('button, a, input')) return
    const key = event.metaKey || event.ctrlKey || event.altKey ? event.key : (VIM_KEYS[event.key] ?? event.key)
    if (isNavKey(key)) {
      event.preventDefault()
      event.stopPropagation()
      if (checkbox) checkbox.closest<HTMLElement>('[role="grid"]')?.focus({ preventScroll: true })
      const height = scrollRef.current?.clientHeight ?? 0
      const columns = isGrid ? gridColumns(scrollRef.current) : 1
      const pageSize = Math.max(1, Math.floor(height / (isGrid ? TILE_ROW_HEIGHT : ROW_HEIGHT)))
      const next = isGrid ? nextTileIndex(focusIndex, key, folders, entries.length - folders, columns, pageSize) : nextIndex(focusIndex, key, entries.length, 1, pageSize)
      const target = entries[next]
      if (target) onSelection({ type: 'move', id: target.id, ordered, mode: event.shiftKey ? 'extend' : event.ctrlKey || event.metaKey ? 'focus' : 'select' })
      return
    }
    if (event.key === ' ' && selection.focus !== null) {
      event.preventDefault()
      event.stopPropagation()
      const focused = entries[focusIndex]
      if (event.ctrlKey || event.metaKey) onSelection({ type: 'click', id: selection.focus, ordered, modifiers: { shift: false, toggle: true } })
      else if (props.canOpen && focused && !focused.isDir) onOpen(focused)
      return
    }
    props.onShortcut(event)
  }

  const bind = (entry: FileEntry): EntryBinding => ({
    onNameClick: (event) => {
      event.stopPropagation()
      if (!props.canOpen || event.shiftKey || event.ctrlKey || event.metaKey) {
        onSelection({ type: 'click', id: entry.id, ordered, modifiers: { shift: event.shiftKey, toggle: event.metaKey || event.ctrlKey } })
      } else onOpen(entry)
    },
    onToggle: () => onSelection({ type: 'click', id: entry.id, ordered, modifiers: { shift: false, toggle: true } }),
    onClick: (event) => {
      if (!(event.target instanceof Node) || !event.currentTarget.contains(event.target)) return
      if (coarse && props.canOpen) {
        onOpen(entry)
        return
      }
      onSelection({ type: 'click', id: entry.id, ordered, modifiers: { shift: event.shiftKey, toggle: event.metaKey || event.ctrlKey } })
    },
    onDoubleClick: () => { if (props.canOpen) onOpen(entry) },
    onContextMenu: () => onSelection({ type: 'contextTarget', id: entry.id }),
    onDragStart: (event) => {
      const ids = selection.ids.has(entry.id) ? [...selection.ids] : [entry.id]
      beginEntryDrag(event, ids, t.plural('files.dragLabel', ids.length))
    },
    onDragEnd: endEntryDrag,
    onDropEntries: (ids) => props.onEntriesDropped(ids, entry),
    onDropFiles: (transfer) => props.onFilesDropped(transfer, entry),
    menu: () => props.entryMenu(entry),
    editor: props.editorFor(entry),
    draggable: props.canDropEntries && props.editorFor(entry) === null,
    canDrop: props.canDropEntries || props.canDropFiles,
  })

  const surfaceDrop = useDropTarget({ enabled: props.canDropFiles, onFiles: (transfer) => props.onFilesDropped(transfer, null) })
  const box = marquee.box ? normalizeRect(marquee.box.from.x, marquee.box.from.y, marquee.box.to.x, marquee.box.to.y) : null
  const content = isGrid ? <EntryTiles entries={entries} folders={folders} selection={selection} label={props.label} bind={bind} /> : <EntryTable entries={entries} sorting={props.sorting} selection={selection} label={props.label} bind={bind} onSort={props.onSort} />

  return (
    <ContextMenu entries={props.menu} disabled={entries.length === 0}>
      <div
        ref={scrollRef}
        onKeyDown={onKeyDown}
        data-drop={surfaceDrop.isOver || undefined}
        className={cn('scroll-thin relative min-h-0 flex-1 touch-pan-y overflow-auto select-none', ROUND_ACTION_ROOM, surfaceDrop.isOver && 'bg-selected/50 outline-2 -outline-offset-6 outline-primary outline-dashed')}
        {...marquee.handlers}
        {...surfaceDrop.bind}
      >
        {entries.length === 0 ? (
          <div className="absolute inset-0">{props.empty}</div>
        ) : props.paged ? (
          <InfiniteScroll data="entries" preserveUrl buffer={400}>
            {content}
          </InfiniteScroll>
        ) : (
          content
        )}
        {box ? <div aria-hidden="true" className="pointer-events-none absolute top-0 left-0 border border-primary bg-primary/15" style={{ transform: `translate(${box.left}px, ${box.top}px)`, width: box.right - box.left, height: box.bottom - box.top }} /> : null}
      </div>
    </ContextMenu>
  )
}
