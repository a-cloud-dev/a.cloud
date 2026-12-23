import type { KeyboardEvent } from 'react'
import type { Line } from './rows'
import { stepped, type Reorder } from './reorder'
import { shifted, type Edge, type Span } from './time'
import { spanOf, type Draft, type Linking, type TimelineRow } from './types'

const WEEK = 7
const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, PageUp: -WEEK, PageDown: WEEK }
const TURNS: Record<string, number> = { ArrowUp: -1, ArrowDown: 1 }

type Props = {
  lines: readonly Line<TimelineRow>[]
  rows: readonly TimelineRow[]
  today: number
  draft: Draft | null
  setDraft: (draft: Draft | null) => void
  linking: Linking | null
  setLinking: (linking: Linking | null) => void
  isOpen: (row: TimelineRow) => boolean
  fold: (row: TimelineRow) => void
  go: (id: string, part: 'name' | 'bar') => void
  spans: (id: string) => Span | null
  saved: (id: string) => Span | null
  onMove?: (id: string, span: Span) => void
  onOpen?: (id: string) => void
  onLink?: (from: string, to: string) => void
  onReorder?: (move: Reorder) => void
  unlink: (id: string) => boolean
}

export function useKeys({ lines, rows, today, draft, setDraft, linking, setLinking, isOpen, fold, go, spans, saved, onMove, onOpen, onLink, onReorder, unlink }: Props) {
  const at = (id: string) => lines.findIndex((line) => line.row.id === id)

  const commit = () => {
    if (!draft) return
    const held = saved(draft.id)
    setDraft(null)
    if (held?.start !== draft.span.start || held.end !== draft.span.end) onMove?.(draft.id, draft.span)
  }

  const create = (id: string) => {
    if (!onMove) return
    setDraft({ id, span: { start: today, end: today + WEEK - 1 } })
    go(id, 'bar')
  }

  const onName = (event: KeyboardEvent, line: Line<TimelineRow>) => {
    if (event.altKey) {
      const move = onReorder ? stepped(rows, line.row.id, event.key) : null
      if (!move) return
      event.preventDefault()
      onReorder?.(move)
      go(line.row.id, 'name')
      return
    }
    const turn = TURNS[event.key]
    const next = turn === undefined ? undefined : lines[at(line.row.id) + turn]
    if (next) go(next.row.id, 'name')
    else if (event.key === 'ArrowRight' && line.parent && !isOpen(line.row)) fold(line.row)
    else if (event.key === 'ArrowLeft' && line.parent && isOpen(line.row)) fold(line.row)
    else if (event.key === 'ArrowLeft' && line.row.parent !== undefined && at(line.row.parent) >= 0) go(line.row.parent, 'name')
    else return
    event.preventDefault()
  }

  const link = (event: KeyboardEvent, from: string) => {
    if (!linking) return
    const turn = TURNS[event.key]
    if (turn !== undefined) {
      for (let next = at(linking.to) + turn; next >= 0 && next < lines.length; next += turn) {
        const row = lines[next]?.row
        if (row && row.id !== from && spanOf(row)) {
          setLinking({ from, to: row.id })
          break
        }
      }
    } else if (event.key === 'Enter') {
      setLinking(null)
      if (linking.to !== from) onLink?.(from, linking.to)
    } else if (event.key === 'Escape') setLinking(null)
    else return
    event.preventDefault()
  }

  const onBar = (event: KeyboardEvent, id: string) => {
    if (linking) return link(event, id)
    const step = STEPS[event.key]
    const turn = TURNS[event.key]
    const span = spans(id)
    if (step !== undefined && span && onMove) {
      const edge: Edge = event.shiftKey ? 'end' : event.altKey ? 'start' : 'move'
      setDraft({ id, span: shifted(edge, span, step) })
    } else if (turn !== undefined) {
      const next = lines[at(id) + turn]
      commit()
      if (next) go(next.row.id, 'bar')
    } else if (event.key === 'Enter') {
      if (!span) create(id)
      else if (draft) commit()
      else onOpen?.(id)
    } else if (event.key === 'Escape' && draft) setDraft(null)
    else if ((event.key === 'Delete' || event.key === 'Backspace') && unlink(id)) commit()
    else if (event.key === 'l' && onLink && span) setLinking({ from: id, to: id })
    else return
    event.preventDefault()
  }

  return { onName, onBar, commit, create }
}
