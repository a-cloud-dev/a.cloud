import type { PointerEvent } from 'react'
import { usePointerDrag } from '../drag'
import { pathOf, route } from './linkPaths'
import type { Line } from './rows'
import { scrollAtEdge } from './scrollAtEdge'
import { shifted, type Span } from './time'
import { ROW, spanOf, type Drag, type Draft, type Linking, type TimelineRow } from './types'

const DRAWN = 6

type Held = { drag: Drag; id: string; base: Span }

type Props = {
  lines: readonly Line<TimelineRow>[]
  from: number
  dayWidth: number
  column: number
  spans: (id: string) => Span | null
  draft: Draft | null
  setDraft: (draft: Draft | null) => void
  linking: Linking | null
  setLinking: (linking: Linking | null) => void
  onMove?: (id: string, span: Span) => void
  onOpen?: (id: string) => void
  onLink?: (from: string, to: string) => void
}

export function useGestures({ lines, from, dayWidth, column, spans, draft, setDraft, linking, setLinking, onMove, onOpen, onLink }: Props) {
  const dayAt = (x: number) => from + Math.floor(x / dayWidth)

  const spanAt = ({ drag, base }: Held, start: number, x: number): Span => {
    if (drag === 'link') return base
    if (drag !== 'draw') return shifted(drag, base, Math.round((x - start) / dayWidth))
    return { start: Math.min(base.start, dayAt(x)), end: Math.max(base.start, dayAt(x)) }
  }

  const { down: hold, move, up, cancel, within } = usePointerDrag<Held>({
    inside: '[data-slot="timeline-body"]',
    onDrag: ({ what, start, at, event }) => {
      scrollAtEdge(event, 'x', column)
      if (what.drag === 'link') setLinking({ from: what.id, to: lines[Math.floor(at.y / ROW)]?.row.id ?? what.id, x: at.x, y: at.y })
      else setDraft({ id: what.id, span: spanAt(what, start.x, at.x), drawing: what.drag === 'draw' })
    },
    onDrop: ({ what, start, at, moved }) => {
      setDraft(null)
      setLinking(null)
      const span = spanAt(what, start.x, at.x)
      if (what.drag === 'link') {
        const line = lines[Math.floor(at.y / ROW)]
        if (line && line.row.id !== what.id && spanOf(line.row)) onLink?.(what.id, line.row.id)
      } else if (what.drag === 'draw') onMove?.(what.id, moved ? span : { start: span.start, end: span.start + DRAWN })
      else if (moved) {
        if (span.start !== what.base.start || span.end !== what.base.end) onMove?.(what.id, span)
      } else if (what.drag === 'move') onOpen?.(what.id)
    },
    onCancel: () => {
      if (draft) setDraft(null)
      if (linking) setLinking(null)
    },
  })

  const down = (event: PointerEvent<HTMLElement>, id: string, drag: Drag) => {
    if (event.button !== 0 || (drag === 'move' && !onMove)) return
    event.stopPropagation()
    if (event.pointerType === 'touch' && (drag === 'move' || drag === 'draw') && !event.currentTarget.matches(':focus')) return
    event.currentTarget.setPointerCapture(event.pointerId)
    const day = dayAt(within(event).x)
    const base = drag === 'draw' ? null : spans(id)
    hold(event, { drag, id, base: base ?? { start: day, end: day } })
  }

  const loose = () => {
    if (!linking || linking.x === undefined || linking.y === undefined) return null
    const at = lines.findIndex((line) => line.row.id === linking.from)
    const span = spans(linking.from)
    return at < 0 || !span ? null : pathOf(route([(span.end + 1 - from) * dayWidth, at * ROW + ROW / 2], [linking.x, linking.y], []))
  }

  return { down, move, up, cancel, loose: loose() }
}
