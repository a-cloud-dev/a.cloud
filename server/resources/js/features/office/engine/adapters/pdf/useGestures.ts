import { useRef, useState, type MouseEvent, type PointerEvent } from 'react'
import type { EngineSession } from '@/ui/editor/engine/session'
import { runCommand } from '@/ui/editor/model/run'
import type { PageLayout } from '@/ui/editor/viewport/layout'
import type { ToolId } from './types'

export type XY = [number, number]

export type Draft =
  | { kind: 'select' | 'rect' | 'line'; page: number; from: XY; to: XY }
  | { kind: 'ink'; page: number; points: XY[] }

type Dragged = Extract<Draft, { to: XY }>

export type Pending = { command: 'annot.note' | 'annot.freetext'; params: Record<string, unknown> }

type PointerClaim = {
  pointerType: string
  preventDefault: () => void
  currentTarget: { focus: (options: FocusOptions) => void; ownerDocument: { getSelection: () => { removeAllRanges: () => void } | null } }
}

type Options = { session: EngineSession; layout: PageLayout; css: number; tool: ToolId | null; readOnly: boolean; disarm: () => void; ask: (pending: Pending) => void }

const MIN_DRAG = 4

function spans(draft: Dragged): [number, number, number, number] {
  const { from, to } = draft
  return [Math.min(from[0], to[0]), Math.min(from[1], to[1]), Math.max(from[0], to[0]), Math.max(from[1], to[1])]
}

function moved(draft: Dragged): boolean {
  return Math.hypot(draft.to[0] - draft.from[0], draft.to[1] - draft.from[1]) >= MIN_DRAG
}

function finishShape(session: EngineSession, tool: ToolId, draft: Dragged, ask: (pending: Pending) => void): void {
  const rect = spans(draft)
  const page = draft.page
  if (tool === 'freetext') ask({ command: 'annot.freetext', params: { page, rect } })
  if (tool === 'rectangle') runCommand(session, 'annot.rectangle', { page, rect })
  if (tool === 'oval') runCommand(session, 'annot.oval', { page, rect })
  if (tool === 'redact') runCommand(session, 'redact.mark', { page, rect })
  if (tool === 'line') runCommand(session, 'annot.line', { page, from: draft.from, to: draft.to, arrow: true })
}

export function claimMousePointer(event: PointerClaim): void {
  if (event.pointerType !== 'mouse') return
  event.preventDefault()
  event.currentTarget.ownerDocument.getSelection()?.removeAllRanges()
  event.currentTarget.focus({ preventScroll: true })
}

export function useGestures({ session, layout, css, tool, readOnly, disarm, ask }: Options) {
  const [draft, setDraft] = useState<Draft | null>(null)
  const current = useRef<Draft | null>(null)
  const put = (next: Draft | null) => {
    current.current = next
    setDraft(next)
  }
  const locate = (event: PointerEvent<HTMLElement> | MouseEvent<HTMLElement>, page?: number) => {
    const rect = event.currentTarget.getBoundingClientRect()
    const x = event.clientX - rect.left
    const y = event.clientY - rect.top
    const slot = page === undefined ? layout.slots.find((s) => y >= s.top && y <= s.top + s.height) : layout.slots[page]
    if (!slot) return null
    const at: XY = [Math.min(slot.width, Math.max(0, x - slot.left)) / css, Math.min(slot.height, Math.max(0, y - slot.top)) / css]
    return { page: slot.index, at }
  }
  const down = (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0 || (event.target instanceof Element && event.target.closest('[data-pdf-control]'))) return
    const hit = locate(event)
    if (!hit) return
    claimMousePointer(event)
    event.currentTarget.setPointerCapture(event.pointerId)
    if (tool === null) {
      put({ kind: 'select', page: hit.page, from: hit.at, to: hit.at })
      return
    }
    if (readOnly) return
    if (tool === 'note') {
      ask({ command: 'annot.note', params: { page: hit.page, x: hit.at[0], y: hit.at[1] } })
      disarm()
    } else if (tool === 'ink') put({ kind: 'ink', page: hit.page, points: [hit.at] })
    else put({ kind: tool === 'line' ? 'line' : 'rect', page: hit.page, from: hit.at, to: hit.at })
  }
  const word = (event: MouseEvent<HTMLElement>) => {
    const hit = tool === null ? locate(event) : null
    if (hit) runCommand(session, 'select.word', { page: hit.page, x: hit.at[0], y: hit.at[1] })
  }
  const move = (event: PointerEvent<HTMLElement>) => {
    const open = current.current
    if (!open) return
    const hit = locate(event, open.page)
    if (!hit) return
    if (open.kind === 'ink') put({ ...open, points: [...open.points, hit.at] })
    else {
      const next = { ...open, to: hit.at }
      put(next)
      if (open.kind === 'select' && moved(next)) runCommand(session, 'select.text', { page: open.page, x0: open.from[0], y0: open.from[1], x1: hit.at[0], y1: hit.at[1] })
    }
  }
  const up = () => {
    const open = current.current
    put(null)
    if (!open) return
    if (open.kind === 'ink') {
      if (open.points.length > 2) runCommand(session, 'annot.ink', { page: open.page, strokes: [open.points] })
      disarm()
      return
    }
    if (open.kind === 'select') {
      if (!moved(open)) runCommand(session, 'select.clear', {})
      return
    }
    if (tool && moved(open)) finishShape(session, tool, open, ask)
    if (tool !== 'freetext') disarm()
  }
  return { draft, handlers: { onDoubleClick: word, onPointerDown: down, onPointerMove: move, onPointerUp: up, onPointerCancel: up } }
}
