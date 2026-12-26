import type { PointerEvent } from 'react'
import { usePointerDrag } from '../drag'
import { dropAt, type Drop, type Reorder } from './reorder'
import type { Line } from './rows'
import { scrollAtEdge } from './scrollAtEdge'
import type { TimelineRow } from './types'

type Props = { lines: readonly Line<TimelineRow>[]; head: number; setDrop: (drop: Drop | null) => void; onReorder?: (move: Reorder) => void }

export function useRowDrag({ lines, head, setDrop, onReorder }: Props) {
  const drag = usePointerDrag<string>({
    inside: '[data-slot="timeline-body"]',
    onDrag: ({ what, at, event }) => {
      event.currentTarget.setPointerCapture(event.pointerId)
      scrollAtEdge(event, 'y', head)
      setDrop(dropAt(lines, what, at.y))
    },
    onDrop: ({ what, at, moved }) => {
      if (!moved) return
      const drop = dropAt(lines, what, at.y)
      setDrop(null)
      if (drop) onReorder?.(drop.move)
    },
    onCancel: () => setDrop(null),
  })
  const down = (event: PointerEvent<HTMLElement>, id: string, grip: boolean) => {
    if (onReorder && event.button === 0 && (event.pointerType !== 'touch' || grip)) drag.down(event, id)
  }
  return { ...drag, down }
}
