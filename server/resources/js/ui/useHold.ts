import { useEffect, useRef, type MouseEvent, type PointerEvent, type TouchEvent } from 'react'
import { later } from './timers'

const HOLD_MS = 500
const STRAYS = 10

type Finger = { id: number; x: number; y: number; stop: () => void }

export function useHold(held: (() => void) | undefined) {
  const finger = useRef<Finger | null>(null)
  const isHeld = useRef(false)
  const end = () => {
    finger.current?.stop()
    finger.current = null
  }
  useEffect(() => end, [])
  if (held === undefined) return undefined
  return {
    onPointerDown: (event: PointerEvent) => {
      end()
      isHeld.current = false
      if (!event.isPrimary || event.pointerType === 'mouse' || (event.target instanceof Element && event.target.closest('[data-row-mark]'))) return
      const stop = later(() => {
        isHeld.current = true
        held()
      }, HOLD_MS)
      finger.current = { id: event.pointerId, x: event.clientX, y: event.clientY, stop }
    },
    onPointerMove: (event: PointerEvent) => {
      const from = finger.current
      if (from?.id === event.pointerId && Math.hypot(event.clientX - from.x, event.clientY - from.y) > STRAYS) end()
    },
    onPointerUp: end,
    onPointerCancel: end,
    onTouchEnd: (event: TouchEvent) => {
      if (isHeld.current && event.cancelable) event.preventDefault()
    },
    onClickCapture: (event: MouseEvent) => {
      if (!isHeld.current) return
      isHeld.current = false
      event.preventDefault()
      event.stopPropagation()
    },
    onContextMenuCapture: (event: MouseEvent) => {
      if (finger.current === null) return
      event.preventDefault()
      event.stopPropagation()
    },
  }
}
