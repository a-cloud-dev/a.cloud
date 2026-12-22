import { useState, type CSSProperties, type PointerEvent, type ReactNode } from 'react'
import { cn } from '../../cn'

type Props = {
  axis: 'x' | 'y'
  cursor: string
  label: string
  className?: string
  style?: CSSProperties
  onStart?: () => void
  onMove?: (delta: number) => void
  onEnd: (delta: number) => void
  onClick?: () => void
  children?: (delta: number | null) => ReactNode
}

const CLICK_SLOP = 3

export function DragStrip({ axis, cursor, label, className, style, onStart, onMove, onEnd, onClick, children }: Props) {
  const [drag, setDrag] = useState<{ origin: number; delta: number } | null>(null)
  const read = (event: PointerEvent<HTMLElement>) => (axis === 'x' ? event.clientX : event.clientY)
  return (
    <div
      role="separator"
      aria-label={label}
      tabIndex={-1}
      onPointerDown={(event) => {
        event.preventDefault()
        event.currentTarget.setPointerCapture(event.pointerId)
        onStart?.()
        setDrag({ origin: read(event), delta: 0 })
      }}
      onPointerMove={(event) => {
        if (!drag) return
        const delta = read(event) - drag.origin
        setDrag({ ...drag, delta })
        onMove?.(delta)
      }}
      onPointerUp={() => {
        if (!drag) return
        if (Math.abs(drag.delta) < CLICK_SLOP) onClick?.()
        else onEnd(drag.delta)
        setDrag(null)
      }}
      onPointerCancel={() => setDrag(null)}
      className={cn('absolute touch-none select-none', className)}
      style={{ cursor, ...style }}
    >
      {children?.(drag && Math.abs(drag.delta) >= CLICK_SLOP ? drag.delta : null)}
    </div>
  )
}
