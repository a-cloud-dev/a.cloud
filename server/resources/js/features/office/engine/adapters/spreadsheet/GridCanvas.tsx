import { useReducer, useRef, useSyncExternalStore, type KeyboardEvent, type PointerEvent, type WheelEvent } from 'react'
import { useT } from '@/i18n'
import { PlainInput } from '@/ui/Fields'
import { useGridView } from './useGridView'
import { useScrollBox } from '@/ui/hooks/useScrollBox'
import { runCommand } from '@/ui/editor/model/run'
import type { AdapterContext } from '@/ui/editor/adapter'
import { accept, editOf } from './edit'
import { GridBody, HEADER_HEIGHT, HEADER_WIDTH } from './GridBody'
import { SheetTabs } from './SheetTabs'
import { cellName, clampScroll, scaled, dragTarget, isTyping, navigation, offsets, parseCell, positionAt, rangeName, revealed, visibleCount } from './model'
import { GRID_FIND, GRID_REPLACE } from './FindReplacePanel'
import { EMPTY_GRID } from './empty'
import type { GridView, Scroll } from './types'

type Drag = { kind: 'select'; anchor: { row: number; col: number } } | { kind: 'fill'; source: { top: number; left: number; bottom: number; right: number } } | null

function activeCell(view: GridView): { row: number; col: number } {
  return parseCell(view.active) ?? { row: 0, col: 0 }
}

type Position = { scroll: Scroll; seen: string }

function reducePosition(_: Position, next: Position): Position {
  return next
}

export function GridCanvas({ session, readOnly, collab, viewport, setPanel }: AdapterContext) {
  const t = useT()
  const frame = useRef<HTMLDivElement>(null)
  const box = useScrollBox(frame)
  const [position, setPosition] = useReducer(reducePosition, { scroll: { row: 0, col: 0 }, seen: '' })
  const { scroll } = position
  const setScroll = (next: Scroll) => setPosition({ scroll: next, seen: position.seen })
  const store = editOf(session)
  const edit = useSyncExternalStore(store.subscribe, store.get, store.get)
  const drag = useRef<Drag>(null)
  const zoom = viewport.zoom
  const rows = visibleCount(box.height - HEADER_HEIGHT, 20 * zoom)
  const cols = visibleCount(box.width - HEADER_WIDTH, 64 * zoom)
  const raw = useGridView(session, { row: scroll.row, col: scroll.col, rows, cols }, null, true)
  const view = scaled(raw ?? EMPTY_GRID, zoom)
  const active = activeCell(view)
  if (raw && box.height > 0 && position.seen !== view.active) setPosition({ scroll: revealed(scroll, active, { rows, cols }, view.freeze), seen: view.active })
  const run = (id: string, params: Record<string, unknown> = {}) => {
    if (!readOnly || !session.commands().find((c) => c.id === id)?.replayable) runCommand(session, id, params)
  }
  const commit = (move: { dr: number; dc: number }) => {
    accept(session, move)
    frame.current?.focus()
  }
  const cellAt = (event: PointerEvent): { row: number; col: number } | null => {
    const bounds = frame.current?.getBoundingClientRect()
    if (!bounds) return null
    const row = positionAt({ index: view.rowIndex, sizes: view.rowHeights }, event.clientY - bounds.top - HEADER_HEIGHT)
    const col = positionAt({ index: view.colIndex, sizes: view.colWidths }, event.clientX - bounds.left - HEADER_WIDTH)
    return row === null || col === null ? null : { row, col }
  }
  const onPointerDown = (event: PointerEvent) => {
    const at = cellAt(event)
    if (!at || edit.active) return
    frame.current?.focus()
    const anchor = event.shiftKey ? active : at
    drag.current = { kind: 'select', anchor }
    event.currentTarget.setPointerCapture(event.pointerId)
    run('selection.set', { range: rangeName(anchor, at), active: cellName(anchor.row, anchor.col) })
  }
  const onPointerMove = (event: PointerEvent) => {
    const at = cellAt(event)
    const current = drag.current
    if (!at || !current || event.buttons === 0) return
    if (current.kind === 'select') run('selection.set', { range: rangeName(current.anchor, at), active: cellName(current.anchor.row, current.anchor.col) })
  }
  const onPointerUp = (event: PointerEvent) => {
    const current = drag.current
    drag.current = null
    const at = cellAt(event)
    if (current?.kind !== 'fill' || !at) return
    const target = dragTarget(current.source, at)
    const name = (top: number, left: number, bottom: number, right: number) => rangeName({ row: top, col: left }, { row: bottom, col: right })
    run('edit.autoFill', { source: name(current.source.top, current.source.left, current.source.bottom, current.source.right), target: name(target.top, target.left, target.bottom, target.right) })
  }
  const onKeyDown = (event: KeyboardEvent) => {
    if (edit.active) return
    const mod = event.ctrlKey || event.metaKey
    const key = event.key.toLowerCase()
    if (setPanel && (key === 'f' || key === 'h') && mod && !event.altKey && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault()
      setPanel(key === 'h' && !readOnly && !collab ? GRID_REPLACE : GRID_FIND)
      return
    }
    const shortcut = [mod ? 'Mod' : '', event.altKey ? 'Alt' : '', event.shiftKey ? 'Shift' : '', event.key.length === 1 ? event.key.toUpperCase() : event.key].filter(Boolean).join('+')
    const known = session.commandForShortcut(shortcut)
    if (known && mod) {
      event.preventDefault()
      run(known)
      return
    }
    const move = navigation({ key: event.key, shift: event.shiftKey, mod }, rows - 2)
    if (move) {
      event.preventDefault()
      run(move.id, move.params)
    } else if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault()
      run('edit.clearContents')
    } else if (event.key === 'F2') {
      event.preventDefault()
      store.begin(view.formula, 'grid')
    } else if (isTyping({ key: event.key, mod, alt: event.altKey }) && !readOnly) {
      event.preventDefault()
      store.begin(event.key, 'grid')
    }
  }
  const onWheel = (event: WheelEvent) => {
    const step = (delta: number) => Math.sign(delta) * Math.max(1, Math.round(Math.abs(delta) / 40))
    setScroll(clampScroll({ row: Math.max(0, scroll.row + step(event.deltaY)), col: Math.max(0, scroll.col + (event.shiftKey ? step(event.deltaY) : step(event.deltaX))) }, view.freeze))
  }
  const place = editorBox(view, active)
  const selection = view.selection.at(-1)
  const handle = selection ? handleBox(view, selection) : null
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div
        ref={frame}
        tabIndex={0}
        role="application"
        aria-label={t('office.grid.sheet')}
        data-testid="grid-viewport"
        className="relative min-h-0 flex-1 overflow-hidden bg-background outline-none focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:ring-inset"
        onKeyDown={onKeyDown}
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
      >
        <GridBody view={view} label={t('office.grid.sheet')} zoom={zoom} />
        {handle && !readOnly ? (
          <div
            data-testid="grid-fill-handle"
            className="absolute z-20 size-2 cursor-crosshair border border-background bg-primary"
            style={{ left: handle.left + HEADER_WIDTH - 4, top: handle.top + HEADER_HEIGHT - 4 }}
            onPointerDown={(event) => {
              event.stopPropagation()
              event.currentTarget.setPointerCapture(event.pointerId)
              const [from, to] = [parseCell(view.ranges.at(-1)?.split(':')[0] ?? ''), parseCell(view.ranges.at(-1)?.split(':')[1] ?? view.ranges.at(-1) ?? '')]
              if (from && to) drag.current = { kind: 'fill', source: { top: from.row, left: from.col, bottom: to.row, right: to.col } }
            }}
          />
        ) : null}
        {edit.active && edit.from === 'grid' && place ? (
          <PlainInput
            autoFocus
            aria-label={t('office.grid.cell')}
            data-testid="grid-editor"
            className="absolute z-30 h-auto min-h-0 rounded-none border-primary px-1 text-sm"
            style={{ left: place.left + HEADER_WIDTH, top: place.top + HEADER_HEIGHT, width: Math.max(place.width, 96), height: place.height }}
            value={edit.text}
            onChange={(event) => store.type(event.target.value)}
            onKeyDown={(event) => {
              event.stopPropagation()
              if (event.key === 'Enter') commit({ dr: event.shiftKey ? -1 : 1, dc: 0 })
              else if (event.key === 'Tab') {
                event.preventDefault()
                commit({ dr: 0, dc: event.shiftKey ? -1 : 1 })
              } else if (event.key === 'Escape') {
                store.cancel()
                frame.current?.focus()
              }
            }}
          />
        ) : null}
      </div>
      <SheetTabs session={session} view={view} readOnly={readOnly} />
    </div>
  )
}

function editorBox(view: GridView, active: { row: number; col: number }) {
  const col = view.colIndex.indexOf(active.col)
  const row = view.rowIndex.indexOf(active.row)
  if (col < 0 || row < 0) return null
  return { left: offsets(view.colWidths)[col] ?? 0, top: offsets(view.rowHeights)[row] ?? 0, width: view.colWidths[col] ?? 0, height: view.rowHeights[row] ?? 0 }
}

function handleBox(view: GridView, selection: GridView['selection'][number]) {
  const col = view.colIndex.indexOf(selection.x + selection.w - 1)
  const row = view.rowIndex.indexOf(selection.y + selection.h - 1)
  if (col < 0 || row < 0) return null
  return { left: (offsets(view.colWidths)[col] ?? 0) + (view.colWidths[col] ?? 0), top: (offsets(view.rowHeights)[row] ?? 0) + (view.rowHeights[row] ?? 0) }
}
