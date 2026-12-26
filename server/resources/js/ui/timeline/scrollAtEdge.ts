import type { PointerEvent } from 'react'

const EDGE = 48
const STEP = 24

export function scrollAtEdge(event: PointerEvent<HTMLElement>, axis: 'x' | 'y', inset: number): void {
  const scroller = event.currentTarget.closest('[data-slot="timeline"]')
  if (!scroller) return
  const box = scroller.getBoundingClientRect()
  const [at, first, last] = axis === 'x' ? [event.clientX, box.left, box.right] : [event.clientY, box.top, box.bottom]
  const step = last <= first ? 0 : at > last - EDGE ? STEP : at > first && at < first + inset + EDGE ? -STEP : 0
  if (axis === 'x') scroller.scrollLeft += step
  else scroller.scrollTop += step
}
