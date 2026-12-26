import { useEffect, useEffectEvent, type RefObject } from 'react'
import { frame } from '../timers'

const EDGE_PX = 56
const MAX_SPEED = 18

function autoScrollSpeed(pointerY: number, top: number, bottom: number): number {
  if (pointerY < top + EDGE_PX) return -MAX_SPEED * Math.min(1, (top + EDGE_PX - pointerY) / EDGE_PX)
  if (pointerY > bottom - EDGE_PX) return MAX_SPEED * Math.min(1, (pointerY - (bottom - EDGE_PX)) / EDGE_PX)
  return 0
}

export function useAutoScroll(
  containerRef: RefObject<HTMLElement | null>,
  pointerY: RefObject<number>,
  active: boolean,
  topInset: () => number,
  onScrolled: () => void,
): void {
  const inset = useEffectEvent(topInset)
  const scrolled = useEffectEvent(onScrolled)
  useEffect(() => {
    if (!active) return
    let cancel: () => void = () => undefined
    const step = () => {
      const element = containerRef.current
      if (element) {
        const rect = element.getBoundingClientRect()
        const speed = autoScrollSpeed(pointerY.current, Math.max(rect.top, inset()), rect.bottom)
        if (speed !== 0) {
          const before = element.scrollTop
          element.scrollTop = before + speed
          if (element.scrollTop !== before) scrolled()
        }
      }
      cancel = frame(step)
    }
    cancel = frame(step)
    return () => cancel()
  }, [active, containerRef, pointerY])
}
