import { useRef, type PointerEvent } from 'react'
import { dropAt, type Drop, type Reorder } from './reorder'
import type { Line } from './rows'
import type { TimelineRow } from './types'

const SLACK = 4
const EDGE = 48
const STEP = 18

type Held = { id: string; x: number; y: number; moved: boolean; pointer: number }

type Props = { lines: readonly Line<TimelineRow>[]; head: number; setDrop: (drop: Drop | null) => void; onReorder?: (move: Reorder) => void }

const height = (event: PointerEvent<HTMLElement>) => event.clientY - (event.currentTarget.closest('[data-slot="timeline-body"]')?.getBoundingClientRect().top ?? 0)

function autoScroll(event: PointerEvent<HTMLElement>, head: number) {
  const scroller = event.currentTarget.closest('[data-slot="timeline"]')
  if (!scroller) return
  const box = scroller.getBoundingClientRect()
  if (event.clientY > box.bottom - EDGE && box.bottom > 0) scroller.scrollTop += STEP
  else if (event.clientY < box.top + head + EDGE && event.clientY > box.top + head) scroller.scrollTop -= STEP
}

export function useRowDrag({ lines, head, setDrop, onReorder }: Props) {
  const held = useRef<Held | null>(null)

  const down = (event: PointerEvent<HTMLElement>, id: string, grip: boolean) => {
    if (!onReorder || event.button !== 0 || (event.pointerType === 'touch' && !grip)) return
    held.current = { id, x: event.clientX, y: event.clientY, moved: false, pointer: event.pointerId }
  }

  const move = (event: PointerEvent<HTMLElement>) => {
    const gesture = held.current
    if (!gesture || gesture.pointer !== event.pointerId) return
    if (event.buttons === 0) {
      held.current = null
      return
    }
    if (!gesture.moved) {
      if (Math.abs(event.clientX - gesture.x) <= SLACK && Math.abs(event.clientY - gesture.y) <= SLACK) return
      gesture.moved = true
      event.currentTarget.setPointerCapture(event.pointerId)
    }
    autoScroll(event, head)
    setDrop(dropAt(lines, gesture.id, height(event)))
  }

  const up = (event: PointerEvent<HTMLElement>) => {
    const gesture = held.current
    held.current = null
    if (!gesture || gesture.pointer !== event.pointerId || !gesture.moved) return
    const drop = dropAt(lines, gesture.id, height(event))
    setDrop(null)
    if (drop) onReorder?.(drop.move)
  }

  const cancel = () => {
    held.current = null
    setDrop(null)
  }

  return { down, move, up, cancel }
}
