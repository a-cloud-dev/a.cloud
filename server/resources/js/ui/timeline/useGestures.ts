import { useRef, type PointerEvent } from 'react'
import { pathOf, route } from './linkPaths'
import type { Line } from './rows'
import { shifted, type Span } from './time'
import { ROW, spanOf, type Drag, type Draft, type Linking, type TimelineRow } from './types'

const SLACK = 3
const EDGE = 40
const STEP = 24
const DRAWN = 6

type Held = { drag: Drag; id: string; x: number; y: number; base: Span; moved: boolean; pointer: number }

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

const within = (event: PointerEvent<HTMLElement>) => {
  const box = event.currentTarget.closest('[data-slot="timeline-body"]')?.getBoundingClientRect()
  return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) }
}

function autoScroll(event: PointerEvent<HTMLElement>, column: number) {
  const scroller = event.currentTarget.closest('[data-slot="timeline"]')
  if (!scroller) return
  const box = scroller.getBoundingClientRect()
  if (event.clientX > box.right - EDGE) scroller.scrollLeft += STEP
  else if (event.clientX < box.left + column + EDGE && event.clientX > box.left) scroller.scrollLeft -= STEP
}

export function useGestures({ lines, from, dayWidth, column, spans, draft, setDraft, linking, setLinking, onMove, onOpen, onLink }: Props) {
  const held = useRef<Held | null>(null)

  const down = (event: PointerEvent<HTMLElement>, id: string, drag: Drag) => {
    if (event.button !== 0 || (drag === 'move' && !onMove)) return
    event.stopPropagation()
    if (event.pointerType === 'touch' && (drag === 'move' || drag === 'draw') && !event.currentTarget.matches(':focus')) return
    event.currentTarget.setPointerCapture(event.pointerId)
    const { x, y } = within(event)
    const day = from + Math.floor(x / dayWidth)
    held.current = { drag, id, x, y, base: drag === 'draw' ? { start: day, end: day } : (spans(id) ?? { start: day, end: day }), moved: false, pointer: event.pointerId }
  }

  const spanAt = ({ drag, base, x: origin }: Held, x: number): Span => {
    if (drag === 'link') return base
    if (drag !== 'draw') return shifted(drag, base, Math.round((x - origin) / dayWidth))
    const day = from + Math.floor(x / dayWidth)
    return { start: Math.min(base.start, day), end: Math.max(base.start, day) }
  }

  const move = (event: PointerEvent<HTMLElement>) => {
    const gesture = held.current
    if (!gesture || gesture.pointer !== event.pointerId) return
    const { x, y } = within(event)
    gesture.moved ||= Math.abs(x - gesture.x) > SLACK || Math.abs(y - gesture.y) > SLACK
    if (!gesture.moved) return
    autoScroll(event, column)
    if (gesture.drag === 'link') setLinking({ from: gesture.id, to: lines[Math.floor(y / ROW)]?.row.id ?? gesture.id, x, y })
    else setDraft({ id: gesture.id, span: spanAt(gesture, x), drawing: gesture.drag === 'draw' })
  }

  const up = (event: PointerEvent<HTMLElement>) => {
    const gesture = held.current
    held.current = null
    if (!gesture || gesture.pointer !== event.pointerId) return
    const { x, y } = within(event)
    setDraft(null)
    setLinking(null)
    if (gesture.drag === 'link') {
      const line = lines[Math.floor(y / ROW)]
      if (line && line.row.id !== gesture.id && spanOf(line.row)) onLink?.(gesture.id, line.row.id)
    } else if (gesture.drag === 'draw') {
      const span = spanAt(gesture, x)
      onMove?.(gesture.id, gesture.moved ? span : { start: span.start, end: span.start + DRAWN })
    } else if (!gesture.moved) {
      if (gesture.drag === 'move') onOpen?.(gesture.id)
    } else {
      const span = spanAt(gesture, x)
      if (span.start !== gesture.base.start || span.end !== gesture.base.end) onMove?.(gesture.id, span)
    }
  }

  const cancel = () => {
    held.current = null
    if (draft) setDraft(null)
    if (linking) setLinking(null)
  }

  const loose = () => {
    if (!linking || linking.x === undefined || linking.y === undefined) return null
    const at = lines.findIndex((line) => line.row.id === linking.from)
    const span = spans(linking.from)
    return at < 0 || !span ? null : pathOf(route([(span.end + 1 - from) * dayWidth, at * ROW + ROW / 2], [linking.x, linking.y], []))
  }

  return { down, move, up, cancel, loose: loose() }
}
