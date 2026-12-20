import { useRef, useState, type PointerEvent } from 'react'
import { cropMargins, dragRect, type CropRect, type Point, useCropDrag } from './cropDrag'

type Mode = NonNullable<ReturnType<typeof useCropDrag>>

function point(event: PointerEvent<HTMLDivElement>): Point {
  const box = event.currentTarget.getBoundingClientRect()
  return { x: (event.clientX - box.left) / box.width, y: (event.clientY - box.top) / box.height }
}

export function CropDragLayer({ mode }: { mode: Mode }) {
  const start = useRef<{ id: number; from: Point } | null>(null)
  const [draft, setDraft] = useState<CropRect | null>(null)
  const rect = draft ?? mode.rect
  const reset = () => {
    start.current = null
    setDraft(null)
  }
  return (
    <div
      data-testid="pdf-crop-drag"
      aria-hidden="true"
      className="absolute inset-0 z-30 cursor-crosshair touch-none select-none overflow-hidden"
      onPointerDown={(event) => {
        if (mode.busy || !event.isPrimary || event.button !== 0 || start.current) return
        event.preventDefault()
        event.stopPropagation()
        const from = point(event)
        event.currentTarget.setPointerCapture(event.pointerId)
        start.current = { id: event.pointerId, from }
        setDraft(dragRect(from, from))
      }}
      onPointerMove={(event) => {
        const drag = start.current
        if (!drag || drag.id !== event.pointerId) return
        event.stopPropagation()
        setDraft(dragRect(drag.from, point(event)))
      }}
      onPointerUp={(event) => {
        const drag = start.current
        if (!drag || drag.id !== event.pointerId) return
        event.stopPropagation()
        const next = dragRect(drag.from, point(event))
        const box = event.currentTarget.getBoundingClientRect()
        reset()
        if (!mode.busy && next.w * box.width >= 8 && next.h * box.height >= 8) mode.stage(cropMargins(mode.page, next))
      }}
      onPointerCancel={reset}
      onLostPointerCapture={reset}
    >
      {rect && rect.w > 0 && rect.h > 0 ? (
        <svg data-testid="pdf-crop-rectangle" viewBox="0 0 1 1" preserveAspectRatio="none" className="pointer-events-none absolute inset-0 size-full">
          <path d={`M0 0H1V1H0Z M${rect.x} ${rect.y}h${rect.w}v${rect.h}h-${rect.w}Z`} fillRule="evenodd" className="fill-black/20" />
          <rect x={rect.x} y={rect.y} width={rect.w} height={rect.h} vectorEffect="non-scaling-stroke" strokeWidth="2" className="fill-none stroke-primary" />
        </svg>
      ) : null}
    </div>
  )
}
