import { useEffect, useEffectEvent, useState, type RefObject } from 'react'
import { canScroll } from './canScroll'
import { pageTurner, zoomer } from './wheel'

type Props = { onTurn?: (step: 1 | -1) => void; onZoom?: (step: 1 | -1) => void }

export function useWheel(ref: RefObject<HTMLElement | null>, { onTurn, onZoom }: Props): void {
  const [turned] = useState(pageTurner)
  const [zoomed] = useState(zoomer)
  const roll = useEffectEvent((event: WheelEvent) => {
    const isZoom = event.ctrlKey || event.metaKey
    const run = isZoom ? onZoom : onTurn
    if (!run) return
    if (isZoom) event.preventDefault()
    const step = isZoom ? zoomed(event) : turned(event, canScroll(event.target, event.deltaY))
    if (step !== null) run(step)
  })
  useEffect(() => {
    const element = ref.current
    if (!element) return
    const listener = (event: WheelEvent) => roll(event)
    element.addEventListener('wheel', listener, { passive: false })
    return () => element.removeEventListener('wheel', listener)
  }, [ref])
}
