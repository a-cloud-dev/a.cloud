import { useEffect, useLayoutEffect, useRef } from 'react'
import { useElementSize } from '../hooks/useElementSize'

type Props = { needsView: boolean; fit: (size: { width: number; height: number }) => void; zoom: (at: { x: number; y: number }, factor: number) => void }

const SPEED = 0.01

export function useGraphCanvas({ needsView, fit, zoom }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const size = useElementSize(ref)
  const latest = useRef({ fit, zoom })

  useLayoutEffect(() => {
    latest.current = { fit, zoom }
  })

  useLayoutEffect(() => {
    if (needsView && size.width > 0 && size.height > 0) latest.current.fit(size)
  }, [needsView, size])

  useEffect(() => {
    const element = ref.current
    if (!element) return
    const wheel = (event: WheelEvent) => {
      if (!event.ctrlKey && !event.metaKey) return
      event.preventDefault()
      const box = element.getBoundingClientRect()
      latest.current.zoom({ x: event.clientX - box.left, y: event.clientY - box.top }, Math.exp(-event.deltaY * SPEED))
    }
    element.addEventListener('wheel', wheel, { passive: false })
    return () => element.removeEventListener('wheel', wheel)
  }, [])

  return { ref, size }
}
