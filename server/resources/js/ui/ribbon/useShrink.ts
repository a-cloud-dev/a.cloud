import { useLayoutEffect, useState, type RefObject } from 'react'
import { useElementSize } from '../hooks/useElementSize'

export function useShrink(rootRef: RefObject<HTMLElement | null>, steps: number, key: string): number {
  const { width } = useElementSize(rootRef)
  const measured = `${key} ${Math.floor(width)}`
  const [held, setHeld] = useState({ measured, taken: 0 })
  const taken = held.measured === measured ? held.taken : 0
  useLayoutEffect(() => {
    const root = rootRef.current
    if (root && root.scrollWidth > root.clientWidth && taken < steps) setHeld({ measured, taken: taken + 1 })
  }, [rootRef, measured, taken, steps])
  return taken
}
