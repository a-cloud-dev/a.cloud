import { useRef, type ReactNode, type PointerEvent } from 'react'
import { swiped, type Touched } from './swipe'
import { useWheel } from './useWheel'

type Props = { onCheck?: (key: string) => void; onTurn?: (step: 1 | -1) => void; onWheelTurn?: (step: 1 | -1) => void; onZoom?: (step: 1 | -1) => void; children: ReactNode }

function placeOf(event: PointerEvent): Touched | null {
  return event.pointerType === 'touch' && event.isPrimary ? { x: event.clientX, y: event.clientY, at: event.timeStamp } : null
}

export function Gestures({ onCheck, onTurn, onWheelTurn, onZoom, children }: Props) {
  const area = useRef<HTMLDivElement>(null)
  useWheel(area, { onTurn: onWheelTurn, onZoom })
  const from = useRef<Touched | null>(null)
  return (
    <div
      ref={area}
      className="flex h-full min-h-0 flex-1 flex-col"
      onClickCapture={(event) => {
        const mark = event.target instanceof Element ? event.target.closest('[data-check]') : null
        const key = mark?.closest('[data-occ]')?.getAttribute('data-occ')
        if (!key || !onCheck) return
        event.stopPropagation()
        onCheck(key)
      }}
      onPointerDown={(event) => {
        from.current = placeOf(event)
      }}
      onPointerUp={(event) => {
        const to = placeOf(event)
        const step = from.current && to ? swiped(from.current, to) : null
        from.current = null
        if (step !== null) onTurn?.(step)
      }}
      onPointerCancel={() => {
        from.current = null
      }}
    >
      {children}
    </div>
  )
}
